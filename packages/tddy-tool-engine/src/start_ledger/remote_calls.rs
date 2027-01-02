//! The start's log of what it ran on its target (`#coder-start` 8/10): the record's
//! `remote_calls`, folded from the start's `remote_call` events.

use tddy_service_interface::proto::session::start_remote_call::Outcome as StartCallOutcome;
use tddy_service_interface::proto::session::StartRemoteCall;
use tddy_tool_engine_api::api::start_ledger::{RemoteCallOutcome, RemoteCallRecord};

/// A reported call as the record keeps it. The reporter already scrubbed it; this scrubs again, so a
/// start relayed from a daemon that did not still leaves no credential on record.
pub(super) fn remote_call_record(call: StartRemoteCall) -> RemoteCallRecord {
    let outcome = match StartCallOutcome::try_from(call.outcome) {
        Ok(StartCallOutcome::TimedOut) => RemoteCallOutcome::TimedOut,
        Ok(StartCallOutcome::Unreachable) => RemoteCallOutcome::Unreachable,
        Ok(StartCallOutcome::Attached) => RemoteCallOutcome::Attached,
        _ => RemoteCallOutcome::Exited,
    };
    RemoteCallRecord {
        host: call.host,
        command: tddy_remote_shell_redact::command_head(&call.command),
        duration_ms: call.duration_ms,
        outcome,
        exit_code: (outcome == RemoteCallOutcome::Exited).then_some(call.exit_code),
        stderr_tail: tddy_remote_shell_redact::scrub_credentials(&call.stderr_tail),
    }
}
