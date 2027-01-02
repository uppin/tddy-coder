//! Where the history of a terminal that is no longer running comes from.
//!
//! A running terminal answers `GetTerminalHistory` from its live capture. Once its process has
//! exited the capture is gone with it, so a host that records terminals answers from the recording
//! instead — and only then: a running terminal never reads a recording.

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_task_terminal::CaptureRecording;
use tokio::sync::mpsc;

use crate::api::RecordedTerminalHistory;
use crate::bridge::resolved_terminal_id;
use tddy_terminal_rpc_interface::proto::terminal_session::{
    GetTerminalHistoryRequest, TerminalHistoryChunk,
};

/// A host that records no terminal: a stopped terminal has no history.
pub struct NoRecordedHistory;

#[async_trait]
impl RecordedTerminalHistory for NoRecordedHistory {
    async fn recorded(&self, _: &str, _: &str, _: &str) -> Option<CaptureRecording> {
        None
    }
}

/// Serve `GetTerminalHistory` for a terminal that is not running: one forward chunk of its recording,
/// paged as the live capture pages, then the stream closes.
///
/// The request's limits are read as the live path reads them. `default_max_bytes` is the per-frame
/// budget a request that leaves `max_bytes` at zero is given.
pub(super) async fn serve_recorded_history(
    recorded: &dyn RecordedTerminalHistory,
    os_user: &str,
    req: &GetTerminalHistoryRequest,
    default_max_bytes: usize,
) -> Result<mpsc::Receiver<Result<TerminalHistoryChunk, Status>>, Status> {
    let terminal_id = resolved_terminal_id(&req.terminal_id);
    let recording = recorded
        .recorded(os_user, &req.session_id, terminal_id)
        .await
        .ok_or_else(|| Status::not_found("terminal not found or not running"))?;

    let max_bytes = if req.max_bytes == 0 {
        default_max_bytes
    } else {
        req.max_bytes as usize
    };
    // The same window clamp the live path applies: a windowed fill starts no older than the
    // window the client's page scrollback retains.
    let from_offset = if req.window_lines > 0 {
        req.from_offset
            .max(recording.window_start_offset(req.window_lines))
    } else {
        req.from_offset
    };
    let chunk = recording.replay_from(from_offset, req.until_offset, max_bytes);

    let (tx, rx) = mpsc::channel(1);
    let _ = tx
        .send(Ok(TerminalHistoryChunk {
            data: chunk.data,
            start_offset: chunk.start_offset,
            end_offset: chunk.end_offset,
            at_oldest: chunk.at_oldest,
            at_end: chunk.at_end,
        }))
        .await;
    Ok(rx)
}
