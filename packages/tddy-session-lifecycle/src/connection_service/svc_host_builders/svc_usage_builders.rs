use crate::connection_service::DaemonSessionHost;
use std::sync::Arc;

impl DaemonSessionHost {
    /// Install what evaluates sessions' usage bindings (builder). Without it the usage stream, a
    /// `usage` model report and opening a conversation the session would account are refused.
    #[must_use]
    pub fn with_usage_accounting(
        mut self,
        accounting: Arc<dyn tddy_usage_api::api::UsageAccounting>,
    ) -> Self {
        self.installs.usage = Some(accounting);
        self
    }
}
