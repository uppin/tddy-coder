//! The virtual terminal a LiveKit participant serves, with the Codex OAuth prompt it publishes.

use std::sync::Arc;

/// Virtual terminal + in-memory Codex OAuth state and LiveKit metadata channel for `codex_oauth` JSON.
pub(crate) fn terminal_and_codex_oauth_for_livekit(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    view_factory: Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>,
    mouse: bool,
) -> (
    tddy_service::TerminalServiceVirtualTui,
    tokio::sync::watch::Sender<String>,
    tokio::sync::watch::Receiver<String>,
) {
    let oauth_session: tddy_service::CodexOAuthSession = Arc::new(std::sync::Mutex::new(
        tddy_service::CodexOAuthSessionState::default(),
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
        tddy_service::codex_oauth_scan::append_terminal_scan_buffer(&mut b, chunk, 65_536);
        let Some(detected) = tddy_service::codex_oauth_scan::scan_codex_oauth_from_buffer(&b)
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
        g.pending = Some(tddy_service::CodexOAuthPending {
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
    let terminal_service = tddy_service::TerminalServiceVirtualTui::with_output_hook(
        std::sync::Arc::new(tddy_tui::PresenterVirtualTuis::new(
            fs.clone(),
            view_factory,
            mouse,
        )),
        hook,
    );
    (terminal_service, metadata_tx, metadata_rx)
}
