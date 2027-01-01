#[cfg(test)]
use std::time::Duration;

use tddy_service_interface::proto::session_files::{
    ContextFileBatchChunk, ContextManifestEntry, ContextManifestRequest,
    ReadContextFileBatchRequest,
};

use futures_util::StreamExt;
use tddy_rpc::Request;
use tddy_worktree_service_api::api::stream::MpscResultStream;

use tddy_rpc::Status;
use tddy_sandbox_api::api::{ContextEntry, ContextManifest};
use tddy_session_files_api::api::context_sync::ContextSource;

use crate::split_ports::SplitSessions;
use tddy_session_files_api::api::service::LocalSessionFiles;

/// A [`ContextSource`] whose bytes are already in hand.
///
/// The setup fetch reads *every* allow-listed path — that is what populating an empty directory
/// means — so materializing the whole set first and handing it to the synchronous builder costs
/// nothing extra and keeps the transport out of [`ContextSource`]. That matters because the split
/// half's transport is async and this trait is not: bridging the two inside a `manifest()` call
/// would mean blocking a runtime worker on a peer round trip.
pub struct PrefetchedContext {
    entries: Vec<ContextEntry>,
    files: std::collections::BTreeMap<String, Vec<u8>>,
}

impl PrefetchedContext {
    /// Fails rather than serving a partial set: an entry the manifest advertised but whose bytes
    /// never arrived is a context dir missing a rule, and nothing downstream could tell. A link
    /// entry has no bytes to arrive, so it is not asked for any.
    pub fn new(
        entries: Vec<ContextEntry>,
        files: std::collections::BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, Status> {
        if let Some(missing) = entries
            .iter()
            .find(|entry| entry.symlink_target.is_none() && !files.contains_key(&entry.rel_path))
        {
            return Err(Status::internal(format!(
                "the context manifest advertised {:?} but its bytes were never fetched",
                missing.rel_path
            )));
        }
        Ok(Self { entries, files })
    }
}

impl ContextSource for PrefetchedContext {
    fn manifest(&self) -> Result<ContextManifest, Status> {
        Ok(ContextManifest::from_entries(self.entries.clone()))
    }

    fn read(&self, rel_path: &str) -> Result<Vec<u8>, Status> {
        self.files
            .get(rel_path)
            .cloned()
            .ok_or_else(|| Status::not_found(format!("no fetched context file at {rel_path}")))
    }
}

/// One wire manifest entry as a [`ContextEntry`]: an empty `symlink_target` is an ordinary file.
///
/// The inverse of `context_entry_to_wire` in `tddy-session-files`; the two are the only places that
/// spelling is written and read, so the codebase host and the split client cannot disagree about
/// which entries are links.
fn context_entry_from_wire(entry: ContextManifestEntry) -> ContextEntry {
    ContextEntry {
        rel_path: entry.rel_path,
        sha256: entry.sha256,
        size_bytes: entry.size_bytes,
        symlink_target: (!entry.symlink_target.is_empty()).then_some(entry.symlink_target),
    }
}

/// Every frame of one served context read, as the single value the split path below needs.
///
/// Drained rather than sampled: the handler answers a refusal as the call's own error *before* the
/// stream exists, so an error item here can only be one the serving host raised mid-stream — and a
/// manifest that stopped half way must fail this read rather than reach the caller as a project
/// with fewer rules than it has.
///
/// For the *manifest* only. A batch's frames carry the bytes themselves, and collecting those
/// before applying the cap would buffer a dishonest peer's whole overage on this host first —
/// [`ContextRead::files_bounded_as_they_arrive`] is what drains those.
async fn every_frame_of<Frame>(mut frames: MpscResultStream<Frame>) -> Result<Vec<Frame>, Status> {
    let mut collected = Vec::new();
    while let Some(frame) = frames.next().await {
        collected.push(frame?);
    }
    Ok(collected)
}

/// One split session's context read, as its refusals name it: what this host is doing, and which
/// session on which daemon it asked.
///
/// A value rather than a closure so the bounded drain below builds the same message the handler
/// does. The three fields are the whole of it — every refusal on this path says "cannot {verb} a
/// split session without the guidance held beside its codebase", because that is the consequence
/// whichever step failed.
struct ContextRead<'a> {
    /// What the caller is doing — `"start"` or `"resume"`.
    ///
    /// A parameter rather than a word in the message because both paths reach this: a resume that
    /// cannot read its project's guidance re-fetches for the same reason a start does (the
    /// repository moved on while the session was stopped), and an operator reading "cannot start"
    /// about a session that was already running is being told to look in the wrong place.
    verb: &'a str,
    /// The workspace session the guidance is read from, and the daemon holding its checkout.
    codebase_session: &'a str,
    codebase_daemon: &'a str,
}

impl ContextRead<'_> {
    /// Why the split session cannot proceed, preserving the served refusal's own `code`.
    fn refusal(&self, what: &str, status: Status) -> Status {
        let ContextRead {
            verb,
            codebase_session,
            codebase_daemon,
        } = self;
        Status {
            code: status.code(),
            message: format!(
                "cannot {verb} a split session without the guidance held beside its codebase: \
                 {what} from session {codebase_session} on daemon {codebase_daemon} failed: {}",
                status.message()
            ),
        }
    }

    /// Every byte of one batch read, keyed by path — bounded as it arrives, and complete.
    ///
    /// Streamed rather than collected first: the frames carry the bytes, and `size_bytes` on the
    /// manifest is the *peer's* number. A peer that serves more than it advertised is refused on the
    /// frame that crosses the cap, and dropping `frames` there tears its forward down — so the
    /// overage is never held on this host. Collecting first would make the cap a report on an
    /// allocation already made.
    async fn files_bounded_as_they_arrive(
        &self,
        mut frames: MpscResultStream<ContextFileBatchChunk>,
        entries: &[tddy_sandbox_api::api::ContextEntry],
        max_bytes: u64,
    ) -> Result<std::collections::BTreeMap<String, Vec<u8>>, Status> {
        let advertised: std::collections::BTreeMap<&str, u64> = entries
            .iter()
            .map(|entry| (entry.rel_path.as_str(), entry.size_bytes))
            .collect();
        let mut files: std::collections::BTreeMap<String, Vec<u8>> =
            std::collections::BTreeMap::new();
        let mut complete: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut received_bytes: u64 = 0;
        while let Some(frame) = frames.next().await {
            let frame =
                frame.map_err(|status| self.refusal("reading the context files", status))?;
            // The peer names the file each frame belongs to, and a name that was never asked for is
            // a path this host is about to create in the agent's working directory. Refused here
            // rather than filtered, for the reason `context_sync::refuse_unlisted_paths` gives: a
            // peer serving something outside the set is a defect on one side or the other, and
            // dropping it silently leaves the two halves disagreeing about what the agent reads.
            let Some(&size_bytes) = advertised.get(frame.rel_path.as_str()) else {
                return Err(self.refusal(
                    &format!(
                        "the batch carried {:?}, which its manifest never advertised; reading it",
                        frame.rel_path
                    ),
                    Status::permission_denied("context file outside the manifest"),
                ));
            };
            if complete.contains(&frame.rel_path) {
                return Err(self.refusal(
                    &format!(
                        "the batch carried more frames for {:?} after declaring it finished; \
                         reading it",
                        frame.rel_path
                    ),
                    Status::invalid_argument("context file framed twice"),
                ));
            }
            // Bounded as it arrives, because the advertised size is not a promise about how many
            // frames follow it — per file *and* in aggregate, since a batch's whole set is held in
            // memory at once.
            received_bytes = received_bytes.saturating_add(frame.data.len() as u64);
            let bytes = files
                .entry(frame.rel_path.clone())
                // Clamped, because the reservation is a peer-supplied number and an honest one is
                // already under the cap; a dishonest one must not name this host's allocation size.
                .or_insert_with(|| Vec::with_capacity(size_bytes.min(max_bytes) as usize));
            if bytes.len() as u64 + frame.data.len() as u64 > max_bytes
                || received_bytes > max_bytes
            {
                return Err(self.refusal(
                    &format!(
                        "{} streamed more than this host's {max_bytes} byte cap; reading it",
                        frame.rel_path
                    ),
                    Status::invalid_argument("context file over the attachment cap"),
                ));
            }
            bytes.extend_from_slice(&frame.data);
            if frame.end_of_file {
                complete.insert(frame.rel_path);
            }
        }

        // A stream that ended without saying a file was finished is a truncated file, and a
        // truncated `CLAUDE.md` is a wrong `CLAUDE.md`: it drops the project's last rule with
        // nothing downstream able to tell. `end_of_file` is what makes that detectable at all —
        // a byte count alone cannot separate "empty" from "never arrived".
        if let Some(missing) = entries
            .iter()
            .find(|entry| !complete.contains(&entry.rel_path))
        {
            return Err(self.refusal(
                &format!(
                    "the batch never finished {:?}; reading it",
                    missing.rel_path
                ),
                Status::internal("context file stream ended before the file did"),
            ));
        }

        Ok(files)
    }
}

impl SplitSessions {
    /// This daemon's `session_files.SessionFilesService` surface — the one coordinate the two
    /// context reads below are served at, whichever host holds the codebase.
    ///
    /// Reached through `SplitHost::session_files`, which builds it over an `Arc` of a clone of the
    /// host, as the room roster is reached from the split start (`svc_spawn_split_agent`): `Clone`
    /// there is the documented shallow, shared clone, so the surface talks to this daemon's own
    /// config, roster and room slot. Deliberately not
    /// [`Self::self_arc`], which panics unless `runtime.rs` recorded the self handle — a split
    /// session's context read must not depend on wiring only the daemon binary performs.
    fn session_files_of_this_daemon(&self) -> std::sync::Arc<LocalSessionFiles> {
        self.host.session_files()
    }

    /// The project's own guidance, fetched from the daemon that holds the codebase.
    ///
    /// Routed through this daemon's own handlers, exactly as
    /// [`Self::split_roster_from_codebase_host`] routes the roster read, and subject to the
    /// same rule: **a failure is a refusal, never an empty result**. "The codebase host is
    /// unreachable" and "the project has no `CLAUDE.md`" would otherwise produce the same context
    /// dir, and the agent would work an entire session against rules it was never shown, with
    /// nothing anywhere saying so.
    ///
    /// Everything is fetched up front rather than lazily because populating an empty directory
    /// reads every allow-listed path anyway; what it buys is that the synchronous builder never has
    /// to reach a peer ([`PrefetchedContext`]).
    ///
    /// `verb` is what the caller is doing — `"start"` or `"resume"`; [`ContextRead`] documents why
    /// it is a parameter rather than a word in the message.
    /// Every allow-listed path in the addressed host's checkout, with the hash that says whether
    /// it moved.
    ///
    /// Asked of the *service* rather than read here, even when the codebase is on this host: that
    /// surface is what classifies the route, gates the read by
    /// [`DaemonSessionHost::session_context_scope`] and bounds it by this host's
    /// `spawn_worker_request_timeout`. A second local read beside it would be a second answer to
    /// all three — and an unbounded one, which is what a stalled checkout turns into a split start
    /// that never finishes and never says why.
    ///
    /// Collected rather than streamed because the caller bounds the whole set against this host's
    /// attachment cap before spending a read on any of it.
    async fn context_manifest_of(
        &self,
        req: ContextManifestRequest,
    ) -> Result<Vec<ContextManifestEntry>, Status> {
        let frames = self
            .session_files_of_this_daemon()
            .stream_context_manifest(Request::direct(req))
            .await?
            .into_inner();
        every_frame_of(frames).await
    }

    /// The bytes of every path in one request, from the same host and under the same gate and
    /// deadline as [`Self::context_manifest_of`].
    ///
    /// The *stream*, not a `Vec`: these frames carry the bytes, and how many of them follow is the
    /// peer's choice rather than anything its manifest promised. They are bounded as they arrive
    /// (`ContextRead::files_bounded_as_they_arrive`) so a peer serving past the cap is refused —
    /// and its receiver dropped, tearing the forward down — before the overage is held here.
    async fn context_file_batch_of(
        &self,
        req: ReadContextFileBatchRequest,
    ) -> Result<MpscResultStream<ContextFileBatchChunk>, Status> {
        Ok(self
            .session_files_of_this_daemon()
            .stream_read_context_file_batch(Request::direct(req))
            .await?
            .into_inner())
    }

    pub async fn split_context_from_codebase_host(
        &self,
        session_token: &str,
        codebase_session: &str,
        codebase_daemon: &str,
        agent: &str,
        verb: &str,
    ) -> Result<PrefetchedContext, Status> {
        let read = ContextRead {
            verb,
            codebase_session,
            codebase_daemon,
        };

        let manifest = self
            .context_manifest_of(ContextManifestRequest {
                session_token: session_token.to_string(),
                session_id: codebase_session.to_string(),
                daemon_instance_id: codebase_daemon.to_string(),
                agent: agent.to_string(),
            })
            .await
            .map_err(|status| read.refusal("reading the context manifest", status))?;

        let entries: Vec<ContextEntry> =
            manifest.into_iter().map(context_entry_from_wire).collect();
        // A link carries no bytes — it is recreated from its target — so only the files are read,
        // sized and verified below. Links still ride into `PrefetchedContext`, whose syncer is what
        // vets each target before recreating it.
        let files_to_read: Vec<tddy_sandbox_api::api::ContextEntry> = entries
            .iter()
            .filter(|entry| entry.symlink_target.is_none())
            .cloned()
            .collect();

        // Every number below is the *peer's*, and the whole set is about to be held in memory at
        // once. `size_bytes` rides the manifest precisely so a client can refuse before spending a
        // read (PRD § Design), so it is spent here rather than trusted: this host's own
        // `max_attachment_bytes` bounds both one file and the tree, and the refusal happens before
        // the first byte is requested. Without it a peer's manifest is an instruction to allocate.
        let max_bytes = self.config.max_attachment_bytes;
        if let Some(oversized) = files_to_read
            .iter()
            .find(|entry| entry.size_bytes > max_bytes)
        {
            return Err(read.refusal(
                &format!(
                    "the manifest offered {} at {} bytes, over this host's {max_bytes} byte cap; \
                     reading it",
                    oversized.rel_path, oversized.size_bytes
                ),
                Status::invalid_argument("context file over the attachment cap"),
            ));
        }
        let total_bytes: u64 = files_to_read.iter().map(|entry| entry.size_bytes).sum();
        if total_bytes > max_bytes {
            return Err(read.refusal(
                &format!(
                    "the manifest offered {} path(s) totalling {total_bytes} bytes, over this \
                     host's {max_bytes} byte cap; reading them",
                    files_to_read.len()
                ),
                Status::invalid_argument("context manifest over the attachment cap"),
            ));
        }

        // A repository that ships no agent configuration at all is served an empty manifest, and
        // there is nothing to ask for: the batch read refuses an empty path list rather than let a
        // caller spend a round trip on nothing, so the call is not made.
        if files_to_read.is_empty() {
            log::info!(
                "split context: session {codebase_session} on daemon {codebase_daemon} serves no \
                 allow-listed file; the context dir will hold the managed-codebase preamble and \
                 {} link(s)",
                entries.len()
            );
            return PrefetchedContext::new(entries, Default::default());
        }

        // **One** call for the whole set, not one per path. Every byte here is fetched before the
        // agent process exists, so the round trips are dead time the operator waits through: a
        // 120-file `.claude/skills/` tree read one file at a time is 121 sequential peer calls,
        // ~18s on a 150 ms link, and 121 separate chances to trip `PEER_FORWARD_TIMEOUT`. Batched,
        // a split start costs two peer calls whatever the tree's size.
        let frames = self
            .context_file_batch_of(ReadContextFileBatchRequest {
                session_token: session_token.to_string(),
                session_id: codebase_session.to_string(),
                daemon_instance_id: codebase_daemon.to_string(),
                agent: agent.to_string(),
                rel_paths: files_to_read.iter().map(|e| e.rel_path.clone()).collect(),
            })
            .await
            .map_err(|status| read.refusal("reading the context files", status))?;

        let files = read
            .files_bounded_as_they_arrive(frames, &files_to_read, max_bytes)
            .await?;

        // `end_of_file` is the peer's word for it, and on its own that is all truncation detection
        // rests on — a peer that sets the flag early yields a short `CLAUDE.md` this host accepts,
        // writes, and then records in `SyncState` under the *manifest's* hash. The record would
        // then describe bytes that are not on disk, so every later tick sees held == served and
        // never repairs it: one wrong flag, and the agent reads a `CLAUDE.md` missing its last rule
        // for the life of the session.
        //
        // The manifest this host already holds says what the bytes must be, and the bytes are
        // already in memory, so both halves of that claim are checked rather than taken on trust.
        // The size first, because it names the defect precisely (a truncated stream) where a hash
        // mismatch could be either that or corruption in flight.
        for entry in &files_to_read {
            let bytes = files.get(&entry.rel_path).map(Vec::as_slice).unwrap_or(&[]);
            if bytes.len() as u64 != entry.size_bytes {
                return Err(read.refusal(
                    &format!(
                        "the batch served {} byte(s) of {:?}, which its manifest advertised at {} \
                         byte(s); reading it",
                        bytes.len(),
                        entry.rel_path,
                        entry.size_bytes
                    ),
                    Status::internal("context file stream ended before the file did"),
                ));
            }
            let received = tddy_sandbox_api::api::sha256_hex(bytes);
            if received != entry.sha256 {
                return Err(read.refusal(
                    &format!(
                        "the batch served {:?} hashing {received}, which its manifest advertised \
                         as {}; reading it",
                        entry.rel_path, entry.sha256
                    ),
                    Status::internal("context file content does not match its manifest entry"),
                ));
            }
        }

        PrefetchedContext::new(entries, files)
    }
}

/// The bound one batch read is held to **as it arrives**.
///
/// In-crate for the same reason the test in `split_context_from_codebase_host_tests` is: the drain
/// is private to this path, and an integration test could only reach it by standing up a peer that
/// lies about its own manifest — which is the one peer a real serving host never is. Fed a stream
/// directly, the test can be that peer.
///
/// What is being pinned is not only the refusal but *when* it happens. A batch collected first and
/// checked afterwards produces the same `Status` while having already held the whole overage on
/// this host, so both tests below serve their frames over a stream that is never closed: a drain
/// that waits for the end never answers at all.
///
/// PRD: docs/ft/daemon/agent-context-sync.md.
#[cfg(test)]
mod the_bound_a_batch_read_is_held_to_as_it_arrives {
    use std::collections::BTreeMap;

    use pretty_assertions::assert_eq;
    use tddy_rpc::Code;
    use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

    use super::*;

    /// The daemon holding the codebase, and the workspace session whose guidance is being read —
    /// the two coordinates every refusal below names.
    const THIS_HOST: &str = "the-codebase-host";
    const CODEBASE_SESSION: &str = "aaaaaaaa-aaaa-7aaa-8aaa-aaaaaaaaaaaa";

    /// The one path the manifest advertises, and the size it advertises it at — under the cap, so
    /// nothing refuses this read before the bytes start arriving.
    const THE_ADVERTISED_PATH: &str = "CLAUDE.md";
    const THE_ADVERTISED_SIZE: u64 = 4;

    /// What this host allows one context tree. Eight bytes so the frames it takes to cross the cap
    /// are countable in the test rather than generated.
    const A_HOSTS_EIGHT_BYTE_CAP: u64 = 8;

    /// How long the drain is given to answer. Not the behaviour under test: a drain that collects
    /// the batch before applying the cap never answers while the peer holds its stream open, and
    /// this is what turns that into a failure that says so.
    const A_CALLERS_OWN_PATIENCE: Duration = Duration::from_secs(5);

    /// A peer serving one batch of context files, frame by frame, over a stream it never closes.
    ///
    /// Frames are queued *before* the drain runs, so nothing about the test's outcome depends on
    /// the two racing; and the sender stays open afterwards, so "has this host stopped taking
    /// frames" is a question [`Self::is_still_being_drained`] can answer.
    struct APeerServingOneBatch(UnboundedSender<Result<ContextFileBatchChunk, Status>>);

    /// The peer, and the stream this host drains it through.
    fn a_peer_serving_one_batch() -> (
        APeerServingOneBatch,
        MpscResultStream<ContextFileBatchChunk>,
    ) {
        let (frames, drained) = unbounded_channel();
        (
            APeerServingOneBatch(frames),
            MpscResultStream::from(drained),
        )
    }

    impl APeerServingOneBatch {
        /// One more frame of the advertised file, with more to follow.
        fn serves(&self, data: &[u8]) {
            self.0
                .send(Ok(a_frame_of(data, false)))
                .expect("this host is still draining the batch");
        }

        /// The file's last frame, after which the peer's stream closes — as a served batch's does.
        fn serves_the_end_of_the_file(self, data: &[u8]) {
            self.0
                .send(Ok(a_frame_of(data, true)))
                .expect("this host is still draining the batch");
        }

        /// Whether this host is still taking frames. `false` once it has dropped the receiver,
        /// which is what tears the peer's forward down rather than letting it serve into memory.
        fn is_still_being_drained(&self) -> bool {
            self.0.send(Ok(a_frame_of(b"more", false))).is_ok()
        }
    }

    /// One frame of the advertised file, carrying the size its manifest entry claims.
    fn a_frame_of(data: &[u8], end_of_file: bool) -> ContextFileBatchChunk {
        ContextFileBatchChunk {
            rel_path: THE_ADVERTISED_PATH.to_string(),
            data: data.to_vec(),
            total_byte_size: THE_ADVERTISED_SIZE,
            end_of_file,
        }
    }

    /// The manifest this host holds: one path, at the size the peer advertised it.
    ///
    /// `sha256` is what the *handler* checks the assembled bytes against; the drain never reads it,
    /// which is why it is the hash of nothing in particular here.
    fn the_manifest_it_advertised() -> Vec<tddy_sandbox_api::api::ContextEntry> {
        vec![tddy_sandbox_api::api::ContextEntry {
            rel_path: THE_ADVERTISED_PATH.to_string(),
            sha256: tddy_sandbox_api::api::sha256_hex(b"0123"),
            size_bytes: THE_ADVERTISED_SIZE,
            symlink_target: None,
        }]
    }

    /// The split start doing the reading, as its refusals name it.
    fn a_split_start() -> ContextRead<'static> {
        ContextRead {
            verb: "start",
            codebase_session: CODEBASE_SESSION,
            codebase_daemon: THIS_HOST,
        }
    }

    #[tokio::test]
    async fn refuses_a_peer_serving_past_the_cap_without_taking_the_rest_of_its_batch() {
        // Given a peer that has queued twelve bytes of a file it advertised at four, over a stream
        // it never closes
        let (peer, batch) = a_peer_serving_one_batch();
        peer.serves(b"0123");
        peer.serves(b"4567");
        peer.serves(b"89ab");

        // When this host drains that batch under its own eight-byte cap
        let refusal = tokio::time::timeout(
            A_CALLERS_OWN_PATIENCE,
            a_split_start().files_bounded_as_they_arrive(
                batch,
                &the_manifest_it_advertised(),
                A_HOSTS_EIGHT_BYTE_CAP,
            ),
        )
        .await
        .expect("the drain never answered: the batch was collected before the cap was applied")
        .expect_err("a peer serving past this host's cap must be refused");

        // Then the start is refused, naming the file and the cap it crossed
        assert_eq!(refusal.code(), Code::InvalidArgument);
        assert_eq!(
            refusal.message,
            format!(
                "cannot start a split session without the guidance held beside its codebase: \
                 CLAUDE.md streamed more than this host's 8 byte cap; reading it from session \
                 {CODEBASE_SESSION} on daemon {THIS_HOST} failed: context file over the \
                 attachment cap"
            )
        );

        // And the peer's forward is torn down rather than left serving into this host's memory:
        // the advertised size is the peer's number, which is why the cap cannot wait for the end
        assert!(
            !peer.is_still_being_drained(),
            "this host was still taking frames after refusing the batch"
        );
    }

    #[tokio::test]
    async fn assembles_the_bytes_of_a_peer_that_serves_exactly_what_it_advertised() {
        // Given a peer serving its four advertised bytes in two frames, the second declaring the
        // file finished
        let (peer, batch) = a_peer_serving_one_batch();
        peer.serves(b"01");
        peer.serves_the_end_of_the_file(b"23");

        // When this host drains that batch under its own cap
        let files = tokio::time::timeout(
            A_CALLERS_OWN_PATIENCE,
            a_split_start().files_bounded_as_they_arrive(
                batch,
                &the_manifest_it_advertised(),
                A_HOSTS_EIGHT_BYTE_CAP,
            ),
        )
        .await
        .expect("the drain answered an honest peer")
        .expect("a batch inside the cap is served");

        // Then the frames are assembled in order under the path its manifest named
        assert_eq!(
            files,
            BTreeMap::from([(THE_ADVERTISED_PATH.to_string(), b"0123".to_vec())])
        );
    }
}

#[cfg(test)]
mod prefetched_context_tests {
    use pretty_assertions::assert_eq;
    use tddy_rpc::Code;

    use super::*;

    #[test]
    fn an_entry_advertised_without_its_bytes_is_refused() {
        // Given a manifest naming a file whose bytes never arrived
        let advertised = ContextEntry {
            rel_path: "CLAUDE.md".to_string(),
            sha256: "0".repeat(64),
            size_bytes: 4,
            symlink_target: None,
        };

        // When the source is built
        let refusal = PrefetchedContext::new(vec![advertised], Default::default()).err();

        // Then it is refused rather than served as a partial set
        assert_eq!(refusal.map(|status| status.code), Some(Code::Internal));
    }
}
