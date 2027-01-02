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
//! Feature doc: `docs/ft/coder/app-debug-tools.md`. Node n1 (`windows`)
//! publishes this surface; its bodies are implemented in the same PR.
//!
//! The values a caller names, and the [`api::tools::AppDebugTools`] port the exec-tool handler is
//! given, live in the crate's interface (`tddy_app_debug_api`), re-exported here as [`api`].

use std::sync::Arc;

use tddy_app_debug_api::api::admission::Caller;
use tddy_app_debug_api::api::audit_outcome::AuditOutcome;
use tddy_app_debug_api::api::refusal::{Refusal, RefusalCode};

pub use tddy_app_debug_api::api;

pub mod audit;
pub mod caller;
pub mod eligibility;
pub mod eval;
pub mod gate;
pub mod grants;
pub mod native;
pub mod pump;
pub mod service;
pub mod sessions;
pub mod settings;
mod tools;
pub mod windows;

pub use audit::{AuditLog, AuditRecord};
pub use caller::{CallerResolver, TokenCallerResolver};
pub use eligibility::{
    normalise_git_url, Eligibility, ProjectRef, ProjectSource, RegistryProjectSource,
};
pub use eval::{run_eval, APPROVAL_DEADLINE, RESULT_CAP_BYTES, RUN_DEADLINE};
pub use gate::AppDebugGate;
pub use grants::GrantStore;
pub use native::{eval_site, AppDebugNativeEvaluator, EvalSite};
pub use pump::{FrameSink, PumpLimits, RequestPump};
pub use service::AppDebugServiceImpl;
pub use sessions::{SessionFacts, SessionSource, SessionsDirSource};
pub use settings::{AppDebugStatus, SettingsHandle};
pub use windows::{AttachedWindowStream, WindowRegistry};

/// Everything the app debug tools are built from — what the composition root hands over.
pub struct AppDebugParts {
    /// The `app_debug_tools:` section the daemon was started with (or its default).
    pub settings: tddy_daemon_kernel_config::AppDebugToolsConfig,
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
    /// The request path to attached windows (`#app-debug` n2), shared with the attach-stream
    /// forwarding tasks that close a window's route when its source stream ends.
    pump: Arc<RequestPump>,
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
            pump: Arc::new(RequestPump::new(PumpLimits::default(), parts.audit.clone())),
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
        let current = self.settings.current();
        let eligible_projects = self.eligibility.eligible_projects(&current.project_urls);
        let eligible = !eligible_projects.is_empty();
        AppDebugStatus {
            enabled: current.enabled,
            eligible,
            effective: current.enabled && eligible,
            project_urls: current.project_urls,
            eligible_projects,
        }
    }

    /// Validate and adopt `requested` from `caller`, returning the section to persist. Refuses an
    /// agent principal (`permission_denied`) and turning the tools on while no project matches
    /// (`failed_precondition`); audited either way. Turning the tools off detaches every window.
    pub async fn apply_settings(
        &self,
        caller: &Caller,
        requested: tddy_daemon_kernel_config::AppDebugToolsConfig,
    ) -> Result<tddy_daemon_kernel_config::AppDebugToolsConfig, Refusal> {
        let outcome = |phase| {
            AuditRecord::base(
                crate::audit::mint_audit_id(),
                phase,
                caller.principal_as_str(),
                &caller.login,
            )
        };
        if caller.is_agent() {
            let record = outcome(AuditOutcome::Refused);
            let refusal = Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot change the app debug tools settings; only the operator may",
            );
            self.audit_refused(record, &refusal);
            return Err(refusal);
        }
        let current = self.settings.current();
        if requested.enabled
            && self
                .eligibility
                .eligible_projects(&requested.project_urls)
                .is_empty()
        {
            let mut record = outcome(AuditOutcome::Refused);
            record.git_url = requested.project_urls.join(" ");
            let refusal = Refusal::new(
                RefusalCode::FailedPrecondition,
                "no project of this daemon matches the URL list, so the app debug tools cannot \
                 be enabled",
            );
            self.audit_refused(record, &refusal);
            return Err(refusal);
        }
        if requested != current {
            let phase = if requested.enabled != current.enabled {
                AuditOutcome::Toggle
            } else {
                AuditOutcome::UrlList
            };
            let mut record = outcome(phase);
            record.git_url = requested.project_urls.join(" ");
            self.audit.append(&record)?;
        }
        self.settings.replace(requested.clone());
        if current.enabled && !requested.enabled {
            self.windows.detach_all();
        } else if requested != current {
            self.windows.broadcast_availability(self.status().effective);
        }
        Ok(requested)
    }

    /// Write `record` out for a refusal being returned anyway; a trail that cannot record the
    /// refusal is reported, but the refusal itself stands.
    fn audit_refused(&self, mut record: AuditRecord, refusal: &Refusal) {
        record.reason = refusal.reason.clone();
        if let Err(e) = self.audit.append(&record) {
            log::error!(
                "the app debug audit trail could not record the refusal ({}); the refusal \
                 returned to the caller is: {}",
                e.reason,
                refusal.reason
            );
        }
    }

    /// `app_debug.AppDebugService` over this instance.
    #[must_use]
    pub fn service(self: &Arc<Self>) -> AppDebugServiceImpl {
        AppDebugServiceImpl::new(Arc::clone(self))
    }
}
