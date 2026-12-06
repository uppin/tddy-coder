//! Letting a root's language servers go once nobody has used them for the registry's idle limit.
//!
//! The registry knows how long each server has sat unused, but not what this process is doing with
//! it: a root whose graph is still loading, or whose queue an operation holds, sends its server
//! nothing for minutes and is still in use. So each tick first marks those roots used, then reaps.
//! A reaped root's progress sender goes with its server, so its watchers read it idle, and its next
//! use starts a server again.

use std::time::Duration;

use tddy_lsp::registry::LspKey;
use tddy_lsp::LanguageId;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use super::{RootState, WorkspaceIndex};

/// The slowest the reaper ticks: a server unused past its limit is let go within this much more.
const REAP_AT_MOST_EVERY: Duration = Duration::from_secs(60);

/// The fastest the reaper ticks, whatever the idle limit: a limit of zero must not spin it.
const REAP_AT_LEAST_EVERY: Duration = Duration::from_millis(1);

impl WorkspaceIndex {
    /// Let go of idle servers every `min(60 s, idle limit)` until `stop` fires.
    pub(crate) fn spawn_reaper(&self, stop: CancellationToken) {
        let index = self.clone();
        let every = REAP_AT_MOST_EVERY
            .min(self.servers.idle_timeout())
            .max(REAP_AT_LEAST_EVERY);
        tokio::spawn(async move {
            let mut ticks = tokio::time::interval(every);
            ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    () = stop.cancelled() => return,
                    _ = ticks.tick() => index.reap_idle().await,
                }
            }
        });
    }

    /// Mark every busy root's servers used, then let go of every server unused past the limit.
    async fn reap_idle(&self) {
        for key in self.keys_of_busy_roots().await {
            self.servers.touch(&key).await;
        }
        for key in self.servers.reap_idle().await {
            log::info!(
                target: "tddy_index_daemon::index",
                "let the {} server of `{}` go: unused for {:?}",
                key.language,
                key.root.display(),
                self.servers.idle_timeout()
            );
        }
    }

    /// The registry key of every server a busy root may hold: Rust's, and each language one was
    /// reached for at it.
    async fn keys_of_busy_roots(&self) -> Vec<LspKey> {
        let roots = self.roots.lock().await;
        roots
            .iter()
            .filter(|(_, state)| state.is_busy())
            .flat_map(|(root, state)| {
                std::iter::once(LanguageId::RUST)
                    .chain(state.languages.iter().cloned())
                    .map(move |language| LspKey {
                        root: root.clone(),
                        language,
                    })
            })
            .collect()
    }
}

impl RootState {
    /// Whether this root is in use though its server may hear nothing: an operation holds its
    /// queue, or the graph its server is loading is not loaded yet.
    fn is_busy(&self) -> bool {
        let queued = self.gate.try_lock().is_err();
        let loading = self
            .graph
            .as_ref()
            .is_some_and(|graph| graph.still_watching() && !graph.progress().borrow().loaded);
        queued || loading
    }
}
