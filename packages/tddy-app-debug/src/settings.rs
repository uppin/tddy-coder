//! The live `app_debug_tools:` section and what it means right now.

use std::sync::{Arc, RwLock};

use tddy_daemon_kernel::config::AppDebugToolsConfig;

use crate::eligibility::ProjectRef;

/// The section as the daemon is running with it, shared by every reader. The settings service
/// replaces it after persisting an accepted update.
#[derive(Clone)]
pub struct SettingsHandle {
    current: Arc<RwLock<AppDebugToolsConfig>>,
}

impl SettingsHandle {
    #[must_use]
    pub fn new(initial: AppDebugToolsConfig) -> Self {
        Self {
            current: Arc::new(RwLock::new(initial)),
        }
    }

    /// The section as stored. Unreadable state reads as the default — off.
    #[must_use]
    pub fn current(&self) -> AppDebugToolsConfig {
        let _ = &self.current;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement SettingsHandle::current")
    }

    /// Adopt `next` as the running section.
    pub fn replace(&self, next: AppDebugToolsConfig) {
        let _ = next;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement SettingsHandle::replace")
    }
}

/// What the settings screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDebugStatus {
    /// The stored switch.
    pub enabled: bool,
    /// At least one local, live project matches the list.
    pub eligible: bool,
    /// `enabled && eligible`.
    pub effective: bool,
    pub project_urls: Vec<String>,
    pub eligible_projects: Vec<ProjectRef>,
}
