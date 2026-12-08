//! The automations a [`DaemonSessionHost`] carries for the automation tools and the engine
//! (`#automations` 2/4): installed by the composition root, read by the exec-tool handler.

use std::path::Path;
use std::sync::Arc;

use tddy_automations::AutomationStore;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install this host's automations store (builder pattern).
    pub fn with_automations(mut self, automations: Arc<AutomationStore>) -> Self {
        self.installs.automations = Some(automations);
        self
    }

    /// Open this host's automations store under `data_dir` — its projects' automations live at
    /// `<data dir>/projects/<project_id>/automations.json` — and install it. `Err` when the store
    /// cannot be opened: a host that cannot keep its automations does not start half-keeping them.
    pub fn with_automations_opened(
        self,
        data_dir: &Path,
        now_unix_ms: u64,
    ) -> Result<Self, tddy_automations::AutomationError> {
        let automations = Arc::new(AutomationStore::open(data_dir, now_unix_ms)?);
        Ok(self.with_automations(automations))
    }

    /// The store installed with [`Self::with_automations`], or `None` on a host with none.
    pub fn automations(&self) -> Option<Arc<AutomationStore>> {
        self.installs.automations.clone()
    }
}
