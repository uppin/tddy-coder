//! The automations a [`DaemonSessionHost`] carries for the automation tools and the engine
//! (`#automations` 2/4): installed by the composition root, read by the exec-tool handler.

use std::sync::Arc;

use tddy_automations_api::api::host_automations::HostAutomations;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install this host's automations (builder pattern).
    pub fn with_automations(mut self, automations: Arc<dyn HostAutomations>) -> Self {
        self.installs.automations = Some(automations);
        self
    }

    /// The automations installed with [`Self::with_automations`], or `None` on a host with none.
    pub fn automations(&self) -> Option<Arc<dyn HostAutomations>> {
        self.installs.automations.clone()
    }
}
