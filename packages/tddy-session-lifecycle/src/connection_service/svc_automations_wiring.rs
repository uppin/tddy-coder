//! The automations a [`DaemonSessionHost`] carries for the automation tools and the engine
//! (`#automations` 2/4): installed by the composition root, read by the exec-tool handler.

use std::sync::Arc;

use tddy_automations::AutomationStore;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install this host's automations store (builder pattern).
    pub fn with_automations(mut self, automations: Arc<AutomationStore>) -> Self {
        self.automations = Some(automations);
        self
    }

    /// The store installed with [`Self::with_automations`], or `None` on a host with none.
    pub fn automations(&self) -> Option<Arc<AutomationStore>> {
        self.automations.clone()
    }
}
