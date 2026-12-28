//! What is left of the in-process end-to-end helpers: a presenter for the LiveKit terminal suites.
//!
//! The suites that drive the `tddy-coder` program are in `packages/tddy-e2e/coder`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tokio::sync::broadcast;

use tddy_core::{Presenter, SharedBackend};
use tddy_workflow_recipes::TddRecipe;

pub use tddy_tui_testkit::input_encoding as rpc_frontend;

/// `connect_view` callback used by VirtualTui and terminal services.
pub type ViewConnectionFactory = Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>;

/// Spawn Presenter with view connection factory. Returns (presenter_handle, factory, shutdown).
/// Use the factory to create TerminalServiceVirtualTui for LiveKit.
pub fn spawn_presenter_with_view_connection_factory(
    initial_prompt: Option<String>,
) -> (
    thread::JoinHandle<()>,
    ViewConnectionFactory,
    Arc<AtomicBool>,
) {
    let (event_tx, _) = broadcast::channel(256);
    let (intent_tx, intent_rx) = mpsc::channel();
    let output_dir =
        std::env::temp_dir().join(format!("tddy-e2e-livekit-tui-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&output_dir).unwrap();
    let session_dir = std::env::temp_dir().join(format!(
        "tddy-e2e-livekit-tui-session-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&session_dir).unwrap();
    let tddy_data_dir =
        std::env::temp_dir().join(format!("tddy-e2e-livekit-home-{}", uuid::Uuid::new_v4()));
    let mut presenter = Presenter::new(
        "stub",
        "opus",
        Arc::new(TddRecipe::new(
            tddy_git_exec::resolved_git_program().expect("resolve git"),
            tddy_fs_testing::disk_fs(),
        )),
        tddy_data_dir,
        tddy_fs_testing::disk_fs(),
    )
    .with_broadcast(event_tx.clone())
    .with_intent_sender(intent_tx.clone())
    .with_worktree_dir(output_dir.clone());
    let backend = SharedBackend::stub();
    presenter.start_workflow(
        backend,
        output_dir,
        Some(session_dir),
        initial_prompt,
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let presenter = Arc::new(Mutex::new(presenter));
    let presenter_for_factory = presenter.clone();
    let factory: ViewConnectionFactory = Arc::new(move || {
        presenter_for_factory
            .lock()
            .ok()
            .and_then(|p| p.connect_view())
    });

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();
    let presenter_for_thread = presenter.clone();
    let presenter_handle = thread::spawn(move || {
        for _ in 0..1000 {
            if shutdown_clone.load(Ordering::Relaxed) {
                break;
            }
            while let Ok(intent) = intent_rx.try_recv() {
                if let Ok(mut p) = presenter_for_thread.lock() {
                    p.handle_intent(intent);
                }
            }
            if let Ok(mut p) = presenter_for_thread.lock() {
                p.poll_workflow();
            }
            thread::sleep(Duration::from_millis(10));
        }
    });

    (presenter_handle, factory, shutdown)
}
