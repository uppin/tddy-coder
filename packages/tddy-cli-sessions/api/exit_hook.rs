use tddy_task_terminal::TerminalCapture;

/// Work to finish for a terminal once its process has exited and its output is complete: it
/// receives the terminal's capture. The terminal leaves the index only once the returned future
/// completes, and the manager's `exit_hook_settled` waits for it — which is how a resume reads
/// what the previous run's hook recorded.
pub type ExitHook = Box<
    dyn FnOnce(
            std::sync::Arc<std::sync::Mutex<TerminalCapture>>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>
        + Send,
>;
