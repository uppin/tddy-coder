//! The metrics store a [`DaemonSessionHost`] carries for the orchestrator's metrics tools
//! (`#bounds` 12/13): installed by the composition root, read by the exec-tool handler.

use std::sync::Arc;

use tddy_metrics_store::MetricsStore;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install this host's metrics store (builder pattern).
    pub fn with_metrics_store(mut self, store: Arc<MetricsStore>) -> Self {
        self.installs.metrics_store = Some(store);
        self
    }

    /// The store installed with [`Self::with_metrics_store`], or `None` on a host that records none.
    pub fn metrics_store(&self) -> Option<Arc<MetricsStore>> {
        self.installs.metrics_store.clone()
    }
}
