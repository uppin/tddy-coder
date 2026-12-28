use tddy_service_interface::proto::session::start_session_event::Event as StartSessionEventKind;
use tddy_session_store_api::api::output::SESSIONS_SUBDIR;

use std::path::PathBuf;

use tddy_service_interface::proto::session::start_phase::{
    Boundary as StartPhaseBoundary, Step as StartStep,
};
use tddy_service_interface::proto::session::{
    AttachmentMaterializationProgress, StartKeepAlive, StartPhase,
};

use tddy_rpc::Status;

use tddy_service_interface::proto::session::StartSessionEvent;

use tddy_service_interface::proto::session::SessionAttachment;

use std::path::Path;

/// Best-effort removal of partial attachment files after a failed materialization, through the
/// filesystem port.
pub fn cleanup_materialized_attachments_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    written: &[SessionAttachment],
) {
    let attachments_dir = tddy_workflow::session_attachments_root(session_dir);
    for basename in written.iter().map(|a| &a.basename) {
        let path = attachments_dir.join(basename);
        // `metadata_follow`, as before: `is_file` follows a link.
        if !matches!(
            fs.metadata_follow(&path),
            Ok(m) if m.kind == tddy_fs_contract::FsKind::File
        ) {
            continue;
        }
        if let Err(e) = fs.remove_file(&path) {
            log::warn!("cleanup_materialized_attachments: remove {path:?} failed: {e}");
        }
    }
}

/// On-disk size of a just-materialized attachment, through the filesystem port. An unreadable
/// entry reports 0 rather than failing the start — the bytes are already written, and this value
/// only feeds a progress event.
pub fn attachment_size_bytes_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    basename: &str,
) -> u64 {
    fs.metadata_follow(&tddy_workflow::session_attachments_root(session_dir).join(basename))
        .map(|m| m.len)
        .unwrap_or(0)
}

/// Where a start-session request's progress goes while it is being served: attachment
/// materialization, and the start's phases ([`StartPhase`]) beginning and ending.
///
/// `StreamStartSession` supplies the stream's sender; unary `StartSession` supplies
/// [`AttachmentProgressSink::discarding`], so the two entry points run the identical code path and
/// the unary one simply has nowhere to report to.
#[derive(Clone)]
pub struct AttachmentProgressSink {
    pub tx: Option<tokio::sync::mpsc::UnboundedSender<Result<StartSessionEvent, Status>>>,
}

impl AttachmentProgressSink {
    /// A sink that reports nowhere — the unary `StartSession` path.
    pub fn discarding() -> Self {
        Self { tx: None }
    }

    pub fn streaming(
        tx: tokio::sync::mpsc::UnboundedSender<Result<StartSessionEvent, Status>>,
    ) -> Self {
        Self { tx: Some(tx) }
    }

    /// Reports one attachment's progress. A closed receiver (the client hung up) is ignored: the
    /// session start is already under way and is not abandoned because nobody is watching.
    pub fn report(&self, progress: AttachmentMaterializationProgress) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::AttachmentProgress(progress)),
        }));
    }

    /// Reports that `step` of the start has begun.
    pub fn begin_phase(&self, step: StartStep) {
        self.report_phase(step, StartPhaseBoundary::Begin);
    }

    /// Reports that `step` of the start has begun, waiting on what `detail` says — shown to a
    /// person as it is, so never a secret.
    pub fn begin_phase_about(&self, step: StartStep, detail: &str) {
        self.report_phase_with(step, StartPhaseBoundary::Begin, detail);
    }

    /// Reports that `step` of the start has finished. A step that fails reports no end: the stream
    /// terminates with the failure instead.
    pub fn end_phase(&self, step: StartStep) {
        self.report_phase(step, StartPhaseBoundary::End);
    }

    /// Reports that the start is still alive and waiting on `activity`, so a relay that ends a
    /// stream after a quiet spell does not end this one. A closed receiver is ignored.
    pub fn keep_alive(&self, activity: &str) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::KeepAlive(StartKeepAlive {
                activity: activity.to_string(),
            })),
        }));
    }

    /// Reports a line of the clone's progress (`STEP_CLONE`). A closed receiver is ignored, as for
    /// [`Self::report`].
    pub fn clone_progress(&self, progress: tddy_service_interface::proto::session::CloneProgress) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::CloneProgress(progress)),
        }));
    }

    /// Reports a command the start ran on its target, once it ended. A closed receiver is ignored.
    pub fn remote_call(&self, call: tddy_service_interface::proto::session::StartRemoteCall) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::RemoteCall(call)),
        }));
    }

    /// Reports what a command the start is running on its target is doing while it runs: that it
    /// began, or the line it last wrote to its stderr. A closed receiver is ignored, as for
    /// [`Self::remote_call`].
    pub fn remote_call_activity(
        &self,
        activity: tddy_service_interface::proto::session::StartRemoteCallActivity,
    ) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::RemoteCallActivity(activity)),
        }));
    }

    /// Reports that the start cut its worktree: its branch and checkout exist from here on. A
    /// closed receiver is ignored.
    pub fn worktree_ready(
        &self,
        branch: &str,
        worktree: &str,
        base: &tddy_worktree_service::base_freshness::CutBase,
    ) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::WorktreeReady(
                tddy_service_interface::proto::session::StartWorktreeReady {
                    branch: branch.to_string(),
                    worktree: worktree.to_string(),
                    base_commit: base.commit.clone(),
                    base_behind: base.behind,
                },
            )),
        }));
    }

    /// Passes on an event another daemon reported for its half of this start (a split start's
    /// codebase host), unchanged. A closed receiver is ignored, as for [`Self::report`].
    pub fn relay(&self, event: StartSessionEvent) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(event));
    }

    /// A closed receiver is ignored, as for [`Self::report`].
    fn report_phase(&self, step: StartStep, boundary: StartPhaseBoundary) {
        self.report_phase_with(step, boundary, "");
    }

    fn report_phase_with(&self, step: StartStep, boundary: StartPhaseBoundary, detail: &str) {
        let Some(tx) = self.tx.as_ref() else {
            return;
        };
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::Phase(StartPhase {
                step: step as i32,
                boundary: boundary as i32,
                detail: detail.to_string(),
            })),
        }));
    }
}

/// The attachment currently being materialized, bound to where its progress goes.
///
/// A source whose bytes arrive over time reports through this **as they arrive**, so a row's
/// progress bar moves during the transfer. That is not cosmetic: a forwarded stream terminates a
/// relay that goes [`crate::livekit_peer_discovery::PEER_FORWARD_STREAM_IDLE_TIMEOUT`] without a
/// frame, so reporting only once an attachment has fully landed would leave that per-frame deadline
/// covering a whole cross-host transfer.
pub struct AttachmentProgressReporter<'a> {
    pub sink: &'a AttachmentProgressSink,
    pub basename: &'a str,
    pub attachment_index: u32,
    pub attachment_count: u32,
}

impl AttachmentProgressReporter<'_> {
    pub fn report(&self, bytes_done: u64, bytes_total: u64) {
        self.sink.report(AttachmentMaterializationProgress {
            basename: self.basename.to_string(),
            attachment_index: self.attachment_index,
            attachment_count: self.attachment_count,
            bytes_done,
            bytes_total,
        });
    }
}

/// Everything materializing one start-session request's attachments needs: who asked, where the
/// session lives, what to attach, and where progress goes.
///
/// One cohesive context rather than six carried parameters — every field travels together from the
/// per-session-type branch in [`DaemonSessionHost::start_session_core`] down to the copy.
pub struct AttachmentMaterialization<'a> {
    pub session_token: &'a str,
    pub os_user: &'a str,
    pub sessions_base: &'a Path,
    pub session_id: &'a str,
    pub attachments: &'a [SessionAttachment],
    pub progress: &'a AttachmentProgressSink,
}

impl AttachmentMaterialization<'_> {
    pub fn session_dir(&self) -> PathBuf {
        self.sessions_base
            .join(SESSIONS_SUBDIR)
            .join(self.session_id)
    }
}
