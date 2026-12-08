use crate::session_activity_feed::{activity_frame, ActivityTail};
use crate::session_room::checkout_measurement::attachment_basenames;
use crate::session_room::checkout_measurement::checkout_is_repository;
use crate::session_room::checkout_measurement::LocalCheckout;
use crate::session_room::checkout_measurement::MeasuredWorktree;
use crate::session_room::checkout_measurement::{Measurement, WorktreeSource};
use crate::session_room::delta_store::{
    ActivityDelta, DeltaLookupError, DeltaScope, SessionDeltaStore, SESSION_DELTA_RING_BYTES,
    SESSION_DELTA_RING_TICKS,
};
use crate::session_room::wip_ref::{delete_wip_ref, publish_wip_ref, tick_delta, wip_ref_name};
use crate::session_room::wip_ref::{seed_scratch_index_on, write_wip_tree_within};
use log::warn;
use prost::Message as _;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tddy_core::agent_activity::{AgentActivityRecord, STATUS_RUNNING};
use tddy_core::git_head::read_head_commit;
use tddy_daemon_extensions::split_rooms::{RemoteSnapshotSource, SessionTokenMinter};
use tddy_daemon_extensions::OpenedRoom;
use tddy_daemon_kernel::config::{DaemonConfig, DEFAULT_SESSION_ROOM_GIT_TIMEOUT};
use tddy_daemon_kernel::peer_forwarding::daemon_rpc_identity;
use tddy_daemon_kernel::peer_forwarding::session_room_name;
use tddy_daemon_kernel::worktree_snapshot::WorktreeSnapshot;
use tddy_livekit::{
    BroadcastPublisher, JoinedParticipant, LiveKitParticipant, RoomMetadataClient, RpcService,
    TokenGenerator,
};
use tddy_metrics::DaemonMetrics;
use tddy_rpc::Status;
use tddy_service::proto::worktree_activity::{WorktreeActivityEvent, WorktreeActivityKind};
use tddy_service::session_activity::SESSION_ACTIVITY_TOPIC;
use tddy_service::session_agents::SESSION_AGENTS_TOPIC;
use tddy_service::worktree_activity::WORKTREE_ACTIVITY_TOPIC;
use tddy_worktree_service::worktree_measurement::git_output;
use tddy_worktree_service::worktree_measurement::{snapshot_worktree, snapshot_worktree_within};

/// The line each file's section of a git patch begins with.
const PATCH_SECTION_HEADER: &[u8] = b"diff --git ";

/// One file's slice of a `git diff --binary` patch.
///
/// `pub(super)`: a hand compile-fix after the move (see the changeset) — `select_sections`'s
/// closure-bound signature leaks this type to `delta_store`, and the engine's visibility survey
/// misses types inferred at closure parameters.
pub(super) struct PatchSection<'a> {
    /// Every name the section is about — preimage and postimage, which differ for a rename. A call
    /// claims the section if it declared *either*: both are how that one change is described.
    names: Vec<String>,
    /// The single name the section is reported under: its postimage, or its preimage when it
    /// deleted the file — the same choice `git diff --name-only` makes, so a scope's paths and
    /// [`changed_paths_between`] describe one tick the same way.
    reported: String,
    bytes: &'a [u8],
}

impl PatchSection<'_> {
    pub(super) fn names_any_in(&self, claimed: &BTreeSet<&str>) -> bool {
        self.names
            .iter()
            .any(|name| claimed.contains(name.as_str()))
    }
}

/// The bytes of the sections `keep` selects, concatenated in patch order, and the names they are
/// reported under.
pub(super) fn select_sections(
    patch: &[u8],
    keep: impl Fn(&PatchSection<'_>) -> bool,
) -> (Vec<u8>, Vec<String>) {
    let mut bytes = Vec::new();
    let mut names = Vec::new();
    for section in patch_sections(patch) {
        if !keep(&section) {
            continue;
        }
        bytes.extend_from_slice(section.bytes);
        if !section.reported.is_empty() {
            names.push(section.reported);
        }
    }
    (bytes, names)
}

/// Split a patch into one section per file.
fn patch_sections(patch: &[u8]) -> Vec<PatchSection<'_>> {
    let mut starts = Vec::new();
    let mut offset = 0;
    for line in patch.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(PATCH_SECTION_HEADER) {
            starts.push(offset);
        }
        offset += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(index, start)| {
            let end = starts.get(index + 1).copied().unwrap_or(patch.len());
            patch_section(&patch[*start..end])
        })
        .collect()
}

/// Read one section's names out of its own header.
fn patch_section(bytes: &[u8]) -> PatchSection<'_> {
    let mut lines = bytes.split(|byte| *byte == b'\n');
    let header = lines.next().unwrap_or_default();
    let mut preimage = None;
    let mut postimage = None;
    for line in lines {
        // The header ends at the first hunk or binary payload. Past that point a line beginning
        // `--- ` is a removed line of the file's own content, and reading it as a name would take
        // the section's identity from the text it happens to contain.
        if line.starts_with(b"@@")
            || line.starts_with(b"GIT binary patch")
            || line.starts_with(b"Binary files ")
        {
            break;
        }
        if let Some(name) = line.strip_prefix(b"--- ".as_slice()) {
            preimage = side_name(name, "a/");
        } else if let Some(name) = line.strip_prefix(b"+++ ".as_slice()) {
            postimage = side_name(name, "b/");
        } else if let Some(name) = line
            .strip_prefix(b"rename from ".as_slice())
            .or_else(|| line.strip_prefix(b"copy from ".as_slice()))
        {
            preimage = Some(unquoted_name(trimmed_line_end(name)));
        } else if let Some(name) = line
            .strip_prefix(b"rename to ".as_slice())
            .or_else(|| line.strip_prefix(b"copy to ".as_slice()))
        {
            postimage = Some(unquoted_name(trimmed_line_end(name)));
        }
    }
    if preimage.is_none() && postimage.is_none() {
        // A binary file and a bare mode change carry no `---`/`+++` pair at all, so their only
        // names are the ones on the header line.
        (preimage, postimage) = header_names(header);
    }

    let mut names: Vec<String> = Vec::new();
    for name in [preimage.clone(), postimage.clone()].into_iter().flatten() {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        warn!(
            "session_room: a patch section names no file and is served as unclaimed: {}",
            String::from_utf8_lossy(header)
        );
    }
    PatchSection {
        names,
        reported: postimage.or(preimage).unwrap_or_default(),
        bytes,
    }
}

/// The name on a `---`/`+++` line, or `None` for the `/dev/null` that stands in for the side a
/// creation or a deletion does not have.
fn side_name(name: &[u8], prefix: &str) -> Option<String> {
    let name = side_name_terminator_trimmed(trimmed_line_end(name));
    if name == b"/dev/null" {
        return None;
    }
    let name = unquoted_name(name);
    Some(
        name.strip_prefix(prefix)
            .map(str::to_string)
            .unwrap_or(name),
    )
}

/// The two names on a `diff --git a/<old> b/<new>` line.
///
/// Only consulted for a section that has no `---`/`+++` pair, because this is the ambiguous line:
/// an unquoted name may contain a space, and git leaves the split to the reader. Both sides naming
/// the same file is the case that is never ambiguous and is also the common one, so that is what is
/// looked for first; a rename of a spaced name git chose not to quote falls back to the first
/// ` b/`.
fn header_names(header: &[u8]) -> (Option<String>, Option<String>) {
    let Some(rest) = header.strip_prefix(PATCH_SECTION_HEADER) else {
        return (None, None);
    };
    let rest = trimmed_line_end(rest);

    if rest.starts_with(b"\"") {
        // git quotes both names or neither, so a quoted first name means a quoted second one.
        let Some((old, after)) = take_c_quoted(rest) else {
            return (None, None);
        };
        let after = after.strip_prefix(b" ".as_slice()).unwrap_or(after);
        let Some((new, _)) = take_c_quoted(after) else {
            return (None, None);
        };
        return (
            Some(without_prefix(old, "a/")),
            Some(without_prefix(new, "b/")),
        );
    }

    let rest = String::from_utf8_lossy(rest);
    let mut ambiguous = None;
    for (at, _) in rest.match_indices(" b/") {
        let (Some(old), Some(new)) = (
            rest[..at].strip_prefix("a/"),
            rest[at + 1..].strip_prefix("b/"),
        ) else {
            continue;
        };
        if old == new {
            return (Some(old.to_string()), Some(new.to_string()));
        }
        ambiguous.get_or_insert((Some(old.to_string()), Some(new.to_string())));
    }
    ambiguous.unwrap_or((None, None))
}

/// A name as git printed it, C-quoting undone when it was quoted.
fn unquoted_name(name: &[u8]) -> String {
    match take_c_quoted(name) {
        Some((unquoted, _)) => unquoted,
        None => String::from_utf8_lossy(name).into_owned(),
    }
}

/// Undo git's C-style quoting — the form it prints a name in when the name holds a byte that would
/// otherwise be ambiguous — returning the name and whatever followed the closing quote.
fn take_c_quoted(bytes: &[u8]) -> Option<(String, &[u8])> {
    let mut rest = bytes.strip_prefix(b"\"".as_slice())?;
    let mut name = Vec::new();
    loop {
        let byte = *rest.first()?;
        rest = &rest[1..];
        match byte {
            b'"' => {
                // Lossily, because a quoted name is quoted precisely when it holds bytes that may
                // not be text at all; naming it with replacement characters beats dropping the
                // section that mentions it.
                return Some((String::from_utf8_lossy(&name).into_owned(), rest));
            }
            b'\\' => {
                let escaped = *rest.first()?;
                rest = &rest[1..];
                match escaped {
                    b'a' => name.push(0x07),
                    b'b' => name.push(0x08),
                    b'f' => name.push(0x0c),
                    b'n' => name.push(b'\n'),
                    b'r' => name.push(b'\r'),
                    b't' => name.push(b'\t'),
                    b'v' => name.push(0x0b),
                    // Up to three octal digits: git's escape for a byte with no letter form of its
                    // own, which is how every non-ASCII path arrives under `core.quotePath`.
                    b'0'..=b'7' => {
                        let mut value = u32::from(escaped - b'0');
                        for _ in 0..2 {
                            match rest.first() {
                                Some(digit @ b'0'..=b'7') => {
                                    value = value * 8 + u32::from(digit - b'0');
                                    rest = &rest[1..];
                                }
                                _ => break,
                            }
                        }
                        name.push(value as u8);
                    }
                    // `\"` and `\\`, and anything else git decided to escape.
                    other => name.push(other),
                }
            }
            other => name.push(other),
        }
    }
}

/// `name` without git's `a/`/`b/` side prefix.
fn without_prefix(name: String, prefix: &str) -> String {
    name.strip_prefix(prefix)
        .map(str::to_string)
        .unwrap_or(name)
}

/// A patch line without the carriage return a checkout with CRLF endings may leave on it.
fn trimmed_line_end(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r".as_slice()).unwrap_or(line)
}

/// Drop the tab git appends to a `---`/`+++` name that it chose not to quote but that contains a
/// space.
///
/// Git terminates those two lines with a literal tab precisely when the unquoted name holds a
/// space, so that a reader can find where the name ends:
///
/// ```text
/// --- a/plain.txt          (no space  -> no terminator)
/// --- a/sp ace.txt<TAB>    (a space   -> terminated)
/// --- "a/\303\251.txt"     (quoted    -> no terminator, the quotes delimit it)
/// ```
///
/// Stripping one trailing tab is unambiguous: a name git left unquoted cannot itself contain a
/// tab, because git C-quotes any name with a control character in it. Without this, a spaced path
/// arrives as `sp ace.txt\t`, matches no declared path, and every call that edited such a file is
/// served an **empty** patch — indistinguishable from a call that declared nothing.
fn side_name_terminator_trimmed(name: &[u8]) -> &[u8] {
    name.strip_suffix(b"\t".as_slice()).unwrap_or(name)
}
