//! The Codex OAuth prompt a LiveKit participant publishes, read off the terminal it serves.

use std::sync::Arc;

use crate::rpc_surfaces::TerminalOutputHook;

/// The served terminal's output hook, over in-memory Codex OAuth state, and the LiveKit metadata
/// channel it writes the `codex_oauth` JSON to.
pub(crate) fn codex_oauth_hook_for_livekit() -> (
    TerminalOutputHook,
    tokio::sync::watch::Sender<String>,
    tokio::sync::watch::Receiver<String>,
) {
    let oauth_session: tddy_service_interface::CodexOAuthSession = Arc::new(std::sync::Mutex::new(
        tddy_service_interface::CodexOAuthSessionState::default(),
    ));
    let (metadata_tx, metadata_rx) = tokio::sync::watch::channel(String::new());
    let scan_buf = Arc::new(std::sync::Mutex::new(String::new()));
    let session_cl = oauth_session.clone();
    let meta_cl = metadata_tx.clone();
    let buf_cl = scan_buf.clone();
    let hook = Arc::new(move |chunk: &[u8]| {
        let mut b = match buf_cl.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        tddy_service_interface::codex_oauth_scan::append_terminal_scan_buffer(
            &mut b, chunk, 65_536,
        );
        let Some(detected) =
            tddy_service_interface::codex_oauth_scan::scan_codex_oauth_from_buffer(&b)
        else {
            return;
        };
        let mut g = match session_cl.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let update = match &g.pending {
            None => true,
            Some(p) => {
                p.detected.authorize_url != detected.authorize_url
                    || p.detected.callback_port != detected.callback_port
                    || p.detected.state != detected.state
            }
        };
        if !update {
            return;
        }
        g.pending = Some(tddy_service_interface::CodexOAuthPending {
            detected: detected.clone(),
        });
        drop(g);
        let json = serde_json::json!({
            "codex_oauth": {
                "pending": true,
                "authorize_url": detected.authorize_url,
                "callback_port": detected.callback_port,
                "state": detected.state,
            }
        })
        .to_string();
        let _ = meta_cl.send(json);
    });
    (hook, metadata_tx, metadata_rx)
}
