//! A remote shell whose commands are reported to the start's progress.

use tddy_rpc::Status;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

/// `shell`, reporting each command it runs to the start's progress, which is how the start's record
/// comes to list them.
///
/// The reports hold the progress stream only weakly: a recorded shell a session keeps past its
/// start (its pointer's removal on exit, its hook follower) neither keeps the start's stream open
/// nor reports anything once the start is over.
pub(crate) fn recorded_by(
    shell: std::sync::Arc<dyn tddy_remote_shell::RemoteShell>,
    progress: &AttachmentProgressSink,
) -> tddy_remote_shell::RecordedShell {
    tddy_remote_shell::RecordedShell::new(
        shell,
        std::sync::Arc::new(ProgressCalls(
            progress
                .tx
                .as_ref()
                .map(tokio::sync::mpsc::UnboundedSender::downgrade),
        )),
    )
}

/// A [`tddy_remote_shell::RemoteCallSink`] that turns a call's report into the start's
/// `remote_call` event, while the start's progress stream is still open.
struct ProgressCalls(
    Option<
        tokio::sync::mpsc::WeakUnboundedSender<
            Result<tddy_service_interface::proto::session::StartSessionEvent, Status>,
        >,
    >,
);

impl tddy_remote_shell::RemoteCallSink for ProgressCalls {
    fn started(&self, call: tddy_remote_shell::RemoteCallStart) {
        use tddy_service_interface::proto::session::start_remote_call_activity::Activity;
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call_activity(
            tddy_service_interface::proto::session::StartRemoteCallActivity {
                call_id: call.id.0,
                activity: Some(Activity::Started(
                    tddy_service_interface::proto::session::StartRemoteCallStarted {
                        host: call.address.to_string(),
                        command: call.command,
                    },
                )),
            },
        );
    }

    fn output(&self, id: tddy_remote_shell::RemoteCallId, line: String) {
        use tddy_service_interface::proto::session::start_remote_call_activity::Activity;
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call_activity(
            tddy_service_interface::proto::session::StartRemoteCallActivity {
                call_id: id.0,
                activity: Some(Activity::StderrLine(line)),
            },
        );
    }

    fn report(&self, call: tddy_remote_shell::RemoteCallReport) {
        use tddy_remote_shell::RemoteCallOutcome as Ended;
        use tddy_service_interface::proto::session::start_remote_call::Outcome;
        let (outcome, exit_code) = match call.outcome {
            Ended::Exited { code } => (Outcome::Exited, code),
            Ended::TimedOut => (Outcome::TimedOut, 0),
            Ended::Unreachable => (Outcome::Unreachable, 0),
            Ended::Attached => (Outcome::Attached, 0),
        };
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call(
            tddy_service_interface::proto::session::StartRemoteCall {
                host: call.address.to_string(),
                command: call.command,
                duration_ms: u64::try_from(call.duration.as_millis()).unwrap_or(u64::MAX),
                outcome: outcome as i32,
                exit_code,
                stderr_tail: call.stderr_tail,
                call_id: call.id.0,
            },
        );
    }
}
