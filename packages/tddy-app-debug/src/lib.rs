//! App debug tools (`#app-debug`): sessions of tddy-coder projects reach the operator's running
//! dashboard — a browser tab or the Tddy Desktop webview — through `AppDebug*` session tools.
//!
//! This crate owns the decision every one of those tools passes, and everything that decision
//! reads:
//!
//! - [`eligibility`] — which of this daemon's own projects match the Settings URL list;
//! - [`settings`] — what the `app_debug_tools:` section means, and who may change it;
//! - [`grants`] — the operator's per-session switches, held in memory only;
//! - [`windows`] — the operator's attached dashboard windows, their target attested by transport;
//! - [`gate`] — the one decision, used both to offer the tools and to serve them;
//! - [`audit`] — the daemon-owned, write-ahead audit trail;
//! - [`service`] — `app_debug.AppDebugService`.
//!
//! Feature doc: `docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md`. Node n1 (`windows`)
//! publishes this surface; its bodies are implemented in the same PR.

use std::sync::Arc;

pub mod audit;
pub mod caller;
pub mod eligibility;
pub mod eval;
pub mod gate;
pub mod grants;
pub mod native;
pub mod pump;
pub mod refusal;
pub mod service;
pub mod sessions;
pub mod settings;
pub mod windows;

pub use audit::{AuditLog, AuditOutcome, AuditRecord};
pub use caller::{Caller, CallerResolver, Principal, TokenCallerResolver};
pub use eligibility::{
    normalise_git_url, Eligibility, ProjectRef, ProjectSource, RegistryProjectSource,
};
pub use eval::{run_eval, EvalCall, APPROVAL_DEADLINE, RESULT_CAP_BYTES, RUN_DEADLINE};
pub use gate::{Admitted, AppDebugGate, ToolCall};
pub use grants::{Grant, GrantStore};
pub use native::{eval_site, AppDebugNativeEvaluator, EvalSite};
pub use pump::{FrameSink, Outgoing, PumpLimits, RequestPump, WindowAnswer};
pub use refusal::{Refusal, RefusalCode};
pub use service::AppDebugServiceImpl;
pub use sessions::{SessionFacts, SessionSource, SessionsDirSource};
pub use settings::{AppDebugStatus, SettingsHandle};
pub use windows::{AttachedWindowStream, PageDescription, Target, WindowInfo, WindowRegistry};

/// Everything the app debug tools are built from — what the composition root hands over.
pub struct AppDebugParts {
    /// The `app_debug_tools:` section the daemon was started with (or its default).
    pub settings: tddy_daemon_kernel::config::AppDebugToolsConfig,
    /// This daemon's own projects.
    pub projects: Arc<dyn ProjectSource>,
    /// This daemon's sessions, read when the operator grants one.
    pub sessions: Arc<dyn SessionSource>,
    /// Who a session token belongs to, and whether it carries the agent principal.
    pub callers: Arc<dyn CallerResolver>,
    /// Where every call and every settings change is written ahead.
    pub audit: AuditLog,
}

/// The app debug tools of one daemon: one instance shared by the settings service, the exec-tool
/// handler and `AppDebugService`, so all three read the same switch, grants and windows.
pub struct AppDebug {
    settings: SettingsHandle,
    eligibility: Eligibility,
    sessions: Arc<dyn SessionSource>,
    grants: GrantStore,
    windows: WindowRegistry,
    audit: AuditLog,
    callers: Arc<dyn CallerResolver>,
    /// The request path to attached windows (`#app-debug` n2).
    pump: RequestPump,
    /// The desktop host's native evaluation (`#app-debug` n5); `None` off the desktop.
    native: Option<Arc<dyn AppDebugNativeEvaluator>>,
}

impl AppDebug {
    /// Assemble the tools from `parts`. Grants and windows start empty: nothing survives a restart.
    #[must_use]
    pub fn new(parts: AppDebugParts) -> Self {
        Self {
            settings: SettingsHandle::new(parts.settings),
            eligibility: Eligibility::new(parts.projects),
            sessions: parts.sessions,
            grants: GrantStore::new(),
            windows: WindowRegistry::new(),
            pump: RequestPump::new(PumpLimits::default(), parts.audit.clone()),
            native: None,
            audit: parts.audit,
            callers: parts.callers,
        }
    }

    /// The live `app_debug_tools:` section the settings service reads and replaces.
    #[must_use]
    pub fn settings(&self) -> &SettingsHandle {
        &self.settings
    }

    #[must_use]
    pub fn eligibility(&self) -> &Eligibility {
        &self.eligibility
    }

    #[must_use]
    pub fn sessions(&self) -> &Arc<dyn SessionSource> {
        &self.sessions
    }

    #[must_use]
    pub fn grants(&self) -> &GrantStore {
        &self.grants
    }

    #[must_use]
    pub fn windows(&self) -> &WindowRegistry {
        &self.windows
    }

    #[must_use]
    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    #[must_use]
    pub fn callers(&self) -> &Arc<dyn CallerResolver> {
        &self.callers
    }

    /// The request path to attached windows (`#app-debug` n2).
    #[must_use]
    pub fn pump(&self) -> &RequestPump {
        &self.pump
    }

    /// `#app-debug` n5: evaluate a desktop window's approved scripts through `evaluator`.
    #[must_use]
    pub fn with_native_evaluator(mut self, evaluator: Arc<dyn AppDebugNativeEvaluator>) -> Self {
        self.native = Some(evaluator);
        self
    }

    /// The native evaluator, when the host provided one (`#app-debug` n5).
    #[must_use]
    pub fn native_evaluator(&self) -> Option<&Arc<dyn AppDebugNativeEvaluator>> {
        self.native.as_ref()
    }

    /// The gate over this instance's state.
    #[must_use]
    pub fn gate(&self) -> AppDebugGate<'_> {
        AppDebugGate::new(self)
    }

    /// What the settings screen shows: stored switch, effective switch, list, eligible projects.
    pub fn status(&self) -> AppDebugStatus {
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebug::status")
    }

    /// Validate and adopt `requested` from `caller`, returning the section to persist. Refuses an
    /// agent principal (`permission_denied`) and turning the tools on while no project matches
    /// (`failed_precondition`); audited either way. Turning the tools off detaches every window.
    pub async fn apply_settings(
        &self,
        caller: &Caller,
        requested: tddy_daemon_kernel::config::AppDebugToolsConfig,
    ) -> Result<tddy_daemon_kernel::config::AppDebugToolsConfig, Refusal> {
        let _ = (caller, requested);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebug::apply_settings")
    }

    /// `app_debug.AppDebugService` over this instance.
    #[must_use]
    pub fn service(self: &Arc<Self>) -> AppDebugServiceImpl {
        AppDebugServiceImpl::new(Arc::clone(self))
    }
}
