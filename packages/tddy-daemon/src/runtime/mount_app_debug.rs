//! Building the daemon's app debug tools and mounting what serves them (`#app-debug` n1).
//!
//! One `AppDebug` instance — the switch, the grants, the attached windows and the audit trail —
//! is built here at mount and shared three ways: the exec-tool handler's offered-catalog widening
//! and its app debug arm, the settings service's `app_debug_tools:` section, and the
//! `app_debug.AppDebugService` entry below. Grants and windows start empty by design: nothing
//! survives a restart.
//!
//! A daemon built without a way to authenticate builds none: nothing is then offered to any
//! session, and the settings section is neither reported as a status nor accepted.

use std::sync::Arc;

use tddy_app_debug::{
    AppDebug, AppDebugParts, AppDebugServiceImpl, AuditLog, RegistryProjectSource,
    SessionsDirSource, TokenCallerResolver,
};
use tddy_service::proto::app_debug::AppDebugServiceServer;

use super::build_context::BuildContext;
use super::mount::{Hosted, Mount};

impl BuildContext {
    /// Build the daemon's app debug tools and attach them to the handler that offers and serves
    /// them. The one instance every reader shares, built from what the daemon was started with.
    pub(super) fn build_app_debug(&mut self, mount: &Mount, hosted: &Hosted) {
        let tddy_data_dir = self.identity.keys.tddy_data_dir.clone();
        let users = self.config.users.clone();
        let audit = AuditLog::at(tddy_data_dir.join("audit"));
        // The audit trail rotates at startup on the daemon's regular log retention (D9): the same
        // `log.rotation.max_rotated` the daemon's own log files keep, 5 without the key.
        let max_rotated = self
            .config
            .log
            .as_ref()
            .and_then(|log| log.rotation.as_ref())
            .map(|rotation| rotation.max_rotated)
            .unwrap_or(5);
        if let Err(error) = audit.rotate_at_startup(max_rotated) {
            log::error!("the app debug audit trail did not rotate at startup: {error}");
        }
        let app_debug = AppDebug::new(AppDebugParts {
            settings: self.config.app_debug_tools.clone().unwrap_or_default(),
            projects: Arc::new(RegistryProjectSource::new(
                std::sync::Arc::new(tddy_projects::project_storage::FileProjectStore::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
                Some(tddy_data_dir.clone()),
                users.clone(),
                Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            )),
            sessions: Arc::new(SessionsDirSource::new(
                std::sync::Arc::new(tddy_fs::DiskFs),
                Some(tddy_data_dir.clone()),
                Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            )),
            callers: Arc::new(TokenCallerResolver::new(
                mount.session_tokens.clone(),
                users,
            )),
            audit,
        });
        let tools = Arc::new(match self.options.app_debug_native_evaluator.take() {
            // `#app-debug` n5: the host (Tddy Desktop) hands its native webview evaluation over,
            // so a desktop window's approved scripts start outside the page's CSP.
            Some(evaluator) => app_debug.with_native_evaluator(evaluator),
            None => app_debug,
        });
        hosted.rpc_handlers.attach_app_debug(Arc::clone(&tools));
        self.app_debug = Some(tools);
    }

    /// `app_debug.AppDebugService` — a page attaches its window here, the operator grants a
    /// session and reads the audit trail. Registered beside every other entry, so it rides HTTP
    /// `/rpc` and the desktop's IPC bridge; a daemon that built no tools mounts nothing.
    pub(super) fn mount_app_debug_entry(&mut self) {
        let Some(tools) = self.app_debug.as_ref() else {
            return;
        };
        self.identity.rpc_entries.push(tddy_rpc::ServiceEntry {
            name: AppDebugServiceServer::<AppDebugServiceImpl>::NAME,
            service: Arc::new(AppDebugServiceServer::new(tools.service()))
                as Arc<dyn tddy_rpc::RpcService>,
        });
    }
}
