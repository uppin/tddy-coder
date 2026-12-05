use crate::registry::TaskRegistry;
use crate::registry::TaskRegistryEvent;
use crate::registry::TERMINAL_TASK_TTL;
use crate::task::Retention;
use crate::task::TaskHandle;
use crate::task::TaskStatus;
use crate::task_store::KEPT_TASK_TTL;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, watch};

/// How often the escalation re-checks the task's status while the body has its grace.
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// How long SIGTERM gets to work before the escalation escalates to SIGKILL.
const SIGTERM_GRACE: Duration = Duration::from_secs(2);

/// Safety-net escalation: if the task body does not report terminal within the grace period
/// after cancellation, send SIGTERM then SIGKILL to all registered child PIDs.
pub(crate) async fn escalation_safety_net(handle: Arc<TaskHandle>) {
    const GRACE: Duration = Duration::from_secs(5);

    // Wait GRACE for the body to report terminal on its own.
    let grace_end = tokio::time::Instant::now() + GRACE;
    loop {
        if handle.status().is_terminal() {
            return; // Body handled it cleanly.
        }
        if tokio::time::Instant::now() >= grace_end {
            break;
        }
        tokio::time::sleep(CANCEL_POLL_INTERVAL).await;
    }

    // Body did not terminate — escalate.
    let pids: Vec<u32> = handle.pid_slot.lock().unwrap().clone();
    if pids.is_empty() {
        return;
    }

    #[cfg(unix)]
    {
        // SIGTERM
        for &pid in &pids {
            unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
        }

        // Wait for SIGTERM to take effect.
        tokio::time::sleep(SIGTERM_GRACE).await;

        // SIGKILL if still running.
        if !handle.status().is_terminal() {
            for &pid in &pids {
                unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
            }
        }
    }
}

/// Monitors a task's status watch and, once terminal:
/// 1. Applies the TTL retention timer (5 minutes by default; 24 hours after the finish time for
///    kept tasks, which also live outside the cap).
/// 2. Evicts the task (and over-cap siblings) after the TTL expires.
pub(crate) async fn exit_monitor(
    handle: Arc<TaskHandle>,
    mut status_rx: watch::Receiver<TaskStatus>,
    registry: TaskRegistry,
    event_tx: Arc<broadcast::Sender<TaskRegistryEvent>>,
) {
    // Wait until terminal, emitting Updated on each status change.
    loop {
        if status_rx.borrow().is_terminal() {
            break;
        }
        if status_rx.changed().await.is_err() {
            break;
        }
        let _ = event_tx.send(TaskRegistryEvent::Updated(Arc::clone(&handle)));
    }

    // Emit a final Updated for the terminal status.
    let _ = event_tx.send(TaskRegistryEvent::Updated(Arc::clone(&handle)));

    if handle.retention() == Retention::Kept {
        // Kept tasks are evicted KEPT_TASK_TTL after they finished — for a task restored from the
        // store, that time is already in the past.
        let finished_ms = handle
            .finished_unix_ms()
            .unwrap_or_else(crate::task_log::now_unix_ms);
        let elapsed_ms = crate::task_log::now_unix_ms().saturating_sub(finished_ms);
        let remaining = KEPT_TASK_TTL.saturating_sub(Duration::from_millis(elapsed_ms));
        tokio::time::sleep(remaining).await;
        registry.remove(&handle.id).await;
        return;
    }

    // Trigger cap eviction immediately on completion (a new terminal task may push us over).
    registry.evict_over_cap().await;

    // Wait the TTL, then remove.
    tokio::time::sleep(TERMINAL_TASK_TTL).await;
    registry.remove(&handle.id).await;
}
