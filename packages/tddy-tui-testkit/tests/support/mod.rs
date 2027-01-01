//! A presenter on the stub backend, polled by a thread of its own, for the in-process terminal suites.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tddy_core::workflow::recipe::WorkflowRecipe;
use tddy_core::{stub_shared_backend, Presenter};
use tddy_workflow_recipes::TddRecipe;
use tokio::sync::broadcast;

pub type ViewConnectionFactory = Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>;

pub fn spawn_stub_presenter(
    initial_prompt: Option<String>,
) -> (
    thread::JoinHandle<()>,
    ViewConnectionFactory,
    Arc<AtomicBool>,
) {
    spawn_stub_presenter_with_recipe(
        initial_prompt,
        Arc::new(TddRecipe::new(
            tddy_core::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
            tddy_fs_testing::disk_fs(),
        )),
    )
}

pub fn spawn_stub_presenter_with_recipe(
    initial_prompt: Option<String>,
    recipe: Arc<dyn WorkflowRecipe>,
) -> (
    thread::JoinHandle<()>,
    ViewConnectionFactory,
    Arc<AtomicBool>,
) {
    let (event_tx, _) = broadcast::channel(256);
    let (intent_tx, intent_rx) = std::sync::mpsc::channel();

    let output_dir =
        std::env::temp_dir().join(format!("tddy-tui-testkit-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&output_dir).unwrap();
    let presenter = Presenter::new(
        "stub",
        "opus",
        recipe,
        output_dir.clone(),
        tddy_core::WorkflowHost {
            fs: tddy_fs_testing::disk_fs(),
            engines: Arc::new(tddy_core::RecipeEngines),
            logs: Arc::new(tddy_core::ProcessLog),
        },
    )
    .with_broadcast(event_tx)
    .with_intent_sender(intent_tx);
    let backend = stub_shared_backend();
    let mut presenter = presenter.with_worktree_dir(output_dir.clone());
    presenter.start_workflow(
        backend,
        output_dir,
        None,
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
