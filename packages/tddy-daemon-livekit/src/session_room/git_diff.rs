use std::path::Path;
use std::time::Instant;
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_daemon_kernel_config::DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
use tddy_git_exec_contract::GitProgram;
use tddy_service_interface::proto::worktree_activity::{
    WorktreeActivityEvent, WorktreeActivityKind,
};
use tddy_worktree_service_api::api::host_worktrees::RoomGit;

/// The patch between two trees, or between `HEAD` and a tree when `from` is a commit, limited to
/// `paths`.
///
/// An empty `paths` means the whole diff; otherwise git's own pathspec limiting does the narrowing,
/// so a scoped patch is a real patch rather than a filtered rendering of one — `git apply` cannot
/// tell the difference, which is exactly the property that makes scoping safe.
///
/// `git diff --binary` output, verbatim: the client applies it with `git apply`, so anything this
/// function reformatted would be a difference the client has to understand.
///
/// Fallible on purpose. An empty patch is a **meaningful value** here — it is how a tick says it
/// moved nothing — so returning one for a diff that could not be taken would tell a mirror the
/// checkout is unchanged when it is not, and the mirror would record the tick as applied and never
/// reconcile it.
///
/// The paths are passed after `--`, because a path that happens to look like a revision would
/// otherwise select a commit instead of a file.
pub fn diff_between(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    worktree_root: &Path,
    from: &str,
    to: &str,
    paths: &[String],
) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
    // `--no-ext-diff` and `--no-textconv` because a repository may configure either, and both
    // replace the patch with something for a human to read: a client would receive a rendering
    // `git apply` cannot apply, and would have no way to tell that from a patch that simply failed.
    let mut args = vec![
        "diff",
        "--binary",
        "--no-ext-diff",
        "--no-textconv",
        from,
        to,
    ];
    if !paths.is_empty() {
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
    }
    room_git.output(git, worktree_root, &args, &[], deadline)
}

/// The paths a diff between two trees touches, as plain relative paths.
///
/// `-z`-separated and therefore never C-quoted, unlike the `changed_paths` in room metadata: these
/// are used to open files and to build pathspecs, so a display-quoted name would select nothing.
pub fn changed_paths_between(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    worktree_root: &Path,
    from: &str,
    to: &str,
) -> Result<Vec<String>, String> {
    let deadline = Instant::now() + DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
    let listed = room_git.output(
        git,
        worktree_root,
        &["diff", "--name-only", "-z", "--no-ext-diff", from, to],
        &[],
        deadline,
    )?;
    Ok(listed
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        // Lossily, for the same reason the rest of this module decodes lossily: a repository can
        // hold a path that is not valid UTF-8, and losing every other path over that one would be
        // worse than naming it with replacement characters.
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// What has to be announced to turn `prev` into `next`, numbered from `next_seq`.
///
/// Identical snapshots announce nothing. Polling is how change is detected here, so a poll that
/// spoke about an idle checkout would flood the room at the poll rate.
///
/// A commit that also cleared the working tree is two facts and gets two events, in that order: a
/// receiver that understood only one kind would otherwise silently miss the other. The branch name
/// is not among them — it is state, carried in room metadata, and moving a checkout onto another
/// branch is only ever interesting through the HEAD it lands on. Neither is the untracked count;
/// see [`WorktreeSnapshot::tracked_diff_differs`].
pub fn activity_between(
    prev: &WorktreeSnapshot,
    next: &WorktreeSnapshot,
    next_seq: u64,
    at_unix_ms: u64,
) -> Vec<WorktreeActivityEvent> {
    let mut events = Vec::new();
    let mut seq = next_seq;
    if prev.head_commit != next.head_commit {
        events.push(activity_event(
            WorktreeActivityKind::Commit,
            next,
            seq,
            at_unix_ms,
        ));
        seq += 1;
    }
    if prev.tracked_diff_differs(next) {
        events.push(activity_event(
            WorktreeActivityKind::FilesChanged,
            next,
            seq,
            at_unix_ms,
        ));
    }
    events
}

/// How many changed paths the room's metadata carries before it stops listing them.
///
/// Room metadata is a single string field on the LiveKit server, which rejects an oversized write —
/// and the poll loop holds a change back until the write lands, so an unbounded list would not
/// merely be big, it would wedge the room: the same rejected write retried at the poll rate for as
/// long as the checkout stays that dirty. A branch rebase or a generated-file sweep reaches
/// thousands of paths easily. The counts beside the list are the true totals either way; the list
/// is what a joiner reads to know *which* files, and a reader that needs more than this many names
/// wants the file-access RPCs in the same room, not a bigger metadata blob.
pub const MAX_METADATA_CHANGED_PATHS: usize = 200;

/// The room's metadata: the whole current picture, so a participant joining mid-stream has it
/// without a round trip and without having observed a single event.
///
/// JSON, unlike the events beside it, because this is a LiveKit string field browsers read as well
/// as daemons, and a snapshot rather than a message on a schema-versioned channel.
///
/// `changed_paths` is capped at [`MAX_METADATA_CHANGED_PATHS`]; when it was cut short the object
/// also carries `changed_paths_truncated: true`, so a reader can tell "these are all of them" from
/// "these are the first 200" without comparing the list's length against `changed_files` and
/// guessing. The key is absent when nothing was dropped, so the common case reads as the plain
/// object it always was.
pub fn room_metadata_json(
    snapshot: &WorktreeSnapshot,
    attachments: &[String],
    at_unix_ms: u64,
) -> String {
    room_metadata(snapshot, attachments, at_unix_ms).to_string()
}

fn room_metadata(
    snapshot: &WorktreeSnapshot,
    attachments: &[String],
    at_unix_ms: u64,
) -> serde_json::Value {
    let truncated = snapshot.changed_paths.len() > MAX_METADATA_CHANGED_PATHS;
    let mut metadata = serde_json::json!({
        "head_commit": snapshot.head_commit,
        "branch": snapshot.branch,
        "changed_paths": &snapshot.changed_paths[..snapshot.changed_paths.len().min(MAX_METADATA_CHANGED_PATHS)],
        "changed_files": snapshot.changed_files,
        "lines_added": snapshot.lines_added,
        "lines_removed": snapshot.lines_removed,
        "untracked_files": snapshot.untracked_files,
        "attachments": attachments,
        "updated_at_unix_ms": at_unix_ms,
    });
    if truncated {
        if let Some(object) = metadata.as_object_mut() {
            object.insert("changed_paths_truncated".to_string(), true.into());
        }
    }
    metadata
}

/// The metadata of a room that opens before its checkout could be measured: the empty summary, with
/// `summary_unavailable: true` so a reader does not take it for a clean checkout without a commit.
///
/// The first tick that measures the checkout writes the real summary, and the key is gone.
pub fn unavailable_room_metadata_json(attachments: &[String], at_unix_ms: u64) -> String {
    let mut metadata = room_metadata(&WorktreeSnapshot::default(), attachments, at_unix_ms);
    metadata["summary_unavailable"] = true.into();
    metadata.to_string()
}

/// One event about `snapshot`, of `kind`. Every kind carries the same measurement — the state the
/// checkout is in now — so a receiver never has to know which fields a given kind bothered to fill.
fn activity_event(
    kind: WorktreeActivityKind,
    snapshot: &WorktreeSnapshot,
    seq: u64,
    at_unix_ms: u64,
) -> WorktreeActivityEvent {
    WorktreeActivityEvent {
        kind: kind as i32,
        seq,
        at_unix_ms,
        head_commit: snapshot.head_commit.clone(),
        changed_files: snapshot.changed_files,
        lines_added: snapshot.lines_added,
        lines_removed: snapshot.lines_removed,
    }
}
