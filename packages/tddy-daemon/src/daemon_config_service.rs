//! `daemon_config.DaemonConfigService`: the daemon's own settings, read and written by its UI.
//!
//! The YAML file the daemon was loaded from stays the source of truth. An update validates,
//! rewrites that file, and applies to the running process what can be applied — naming in the
//! response whatever it could not, rather than accepting a change that quietly does nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::Mutex;

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::daemon_config::{
    AppDebugToolsStatus, ClientAllowedAgent, DaemonConfigService as DaemonConfigServiceTrait,
    EligibleProject, GetClientConfigRequest, GetClientConfigResponse, GetConfigRequest,
    GetConfigResponse, GetIntegrationStatusRequest, GetIntegrationStatusResponse,
    IntegrationState as WireIntegrationState, IntegrationStatus as WireIntegrationStatus,
    SandboxedCodebaseSupport, UpdateConfigRequest, UpdateConfigResponse,
};

use crate::config::DaemonConfig;
use crate::daemon_settings::{apply_update, redacted_settings, the_requested_app_debug_tools};

/// Applies a new LiveKit configuration to the running common-room connection.
///
/// Defined in `tddy-daemon-livekit` beside its one implementation, because the supervisor that
/// implements it moved there and a trait cannot be implemented across a dependency the wrong way
/// round. Re-exported so this service's callers name it where they always did.
pub use tddy_daemon_livekit::common_room_supervisor::CommonRoomSupervisor;

/// Decides whether the caller's `session_token` may read or write the daemon's configuration.
/// `true` admits the call; `false` refuses it with `UNAUTHENTICATED`.
pub type SessionTokenAuthenticator = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Serves the daemon's configuration.
pub struct DaemonConfigServiceImpl {
    /// The YAML file an update rewrites. `None` when the daemon was started without one, which
    /// makes every update a refusal — there is nowhere to persist it.
    config_path: Option<PathBuf>,
    config: Arc<Mutex<DaemonConfig>>,
    common_room: Arc<dyn CommonRoomSupervisor>,
    authenticate: SessionTokenAuthenticator,
    /// The board the daemon's integrations report their live state on; `None` until the
    /// composition root installs it with [`Self::with_integration_status`].
    integration_status: Option<Arc<tddy_daemon_extensions::IntegrationStatusBoard>>,
    /// The daemon's app debug tools (`#app-debug` n1); `None` until the composition root
    /// attaches them with [`Self::with_app_debug`]. Without them the section is neither
    /// reported as a status nor accepted, and a daemon with no way to authenticate mounts none.
    app_debug: Option<Arc<tddy_app_debug::AppDebug>>,
}

impl DaemonConfigServiceImpl {
    pub fn new(
        config_path: Option<PathBuf>,
        config: Arc<Mutex<DaemonConfig>>,
        common_room: Arc<dyn CommonRoomSupervisor>,
        authenticate: SessionTokenAuthenticator,
    ) -> Self {
        Self {
            config_path,
            config,
            common_room,
            authenticate,
            integration_status: None,
            app_debug: None,
        }
    }

    /// Serve `GetIntegrationStatus` from `board` (builder).
    #[must_use]
    pub fn with_integration_status(
        mut self,
        board: Arc<tddy_daemon_extensions::IntegrationStatusBoard>,
    ) -> Self {
        self.integration_status = Some(board);
        self
    }

    /// Serve the `app_debug_tools:` section through `tools` (builder, `#app-debug` n1): `GetConfig`
    /// reports its eligibility and effective state, and an `UpdateConfig` carrying the section is
    /// validated and adopted by `tools` — refused from an agent principal, and refused turning the
    /// tools on while no project matches. Without it the section is neither reported nor accepted.
    #[must_use]
    pub fn with_app_debug(mut self, tools: Arc<tddy_app_debug::AppDebug>) -> Self {
        self.app_debug = Some(tools);
        self
    }

    /// Admit the caller, or refuse the call. The daemon's configuration holds its LiveKit
    /// credentials, so an unauthenticated read is a credential leak and an unauthenticated write is
    /// a takeover.
    fn admit(&self, session_token: &str) -> Result<(), Status> {
        if (self.authenticate)(session_token) {
            return Ok(());
        }
        Err(Status::unauthenticated(
            "a valid session token is required to read or write the daemon configuration",
        ))
    }

    /// The file an update writes to, or a refusal when the daemon was started without one — a
    /// daemon with nowhere to persist an update must say so rather than accept a change that is
    /// lost on restart.
    fn writable_config_path(&self) -> Result<&Path, Status> {
        self.config_path.as_deref().ok_or_else(|| {
            Status::failed_precondition(
                "this daemon was started without a config file, so there is nowhere to persist an update",
            )
        })
    }

    /// The app debug tools the composition root attached, or a refusal naming the missing
    /// wiring: a section update answered with no tools to validate it against would be accepted
    /// unvalidated, unaudited and unread back.
    fn attached_app_debug(&self) -> Result<&Arc<tddy_app_debug::AppDebug>, Status> {
        self.app_debug.as_ref().ok_or_else(|| {
            Status::failed_precondition(
                "this daemon's app debug tools were never attached to its settings service, so \
                 the app_debug_tools section can be neither validated nor adopted",
            )
        })
    }
}

/// The section's standing, as the attached tools report it (`#app-debug` n1).
fn the_app_debug_status(tools: &tddy_app_debug::AppDebug) -> AppDebugToolsStatus {
    let status = tools.status();
    AppDebugToolsStatus {
        eligible: status.eligible,
        effective: status.effective,
        eligible_projects: status
            .eligible_projects
            .into_iter()
            .map(|project| EligibleProject {
                project_id: project.project_id,
                name: project.name,
                git_url: project.git_url,
            })
            .collect(),
    }
}

/// One board entry as the wire carries it: the failure only for `UNREACHABLE`, the missing fields
/// only for `MISCONFIGURED`.
fn wire_status(status: tddy_daemon_extensions::IntegrationStatus) -> WireIntegrationStatus {
    use tddy_daemon_extensions::IntegrationState;

    let (state, error, missing_fields) = match status.state {
        IntegrationState::Disabled => (WireIntegrationState::Disabled, String::new(), Vec::new()),
        IntegrationState::Misconfigured { missing } => {
            (WireIntegrationState::Misconfigured, String::new(), missing)
        }
        IntegrationState::Connecting => {
            (WireIntegrationState::Connecting, String::new(), Vec::new())
        }
        IntegrationState::Connected => (WireIntegrationState::Connected, String::new(), Vec::new()),
        IntegrationState::Unreachable { error } => {
            (WireIntegrationState::Unreachable, error, Vec::new())
        }
    };
    WireIntegrationStatus {
        id: status.id,
        label: status.label,
        state: state as i32,
        error,
        missing_fields,
        since_unix_ms: status
            .since
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as i64),
    }
}

/// Replace `path`'s contents with `config` as YAML, atomically: the new file is written beside the
/// target and renamed over it, so a write that fails midway leaves the operator's configuration
/// exactly as it was rather than truncated.
///
/// TODO: re-serializing loses the comments in the operator's file (`dev.desktop.yaml` is heavily
/// commented). Preserving them needs a comment-aware YAML editor, which is a new dependency and so
/// the developer's call.
fn write_config(path: &Path, config: &DaemonConfig) -> Result<(), Status> {
    write_config_on(&tddy_fs::DiskFs, path, config)
}

/// [`write_config`] through the filesystem port.
///
/// The port's atomic write is the same swap-then-rename the temp file did, and carrying the
/// target's mode over the replacement is the port's own rule — so a write that fails midway
/// leaves the operator's configuration exactly as it was, and the file keeps the mode they gave
/// it.
fn write_config_on(fs: &dyn tddy_fs::Fs, path: &Path, config: &DaemonConfig) -> Result<(), Status> {
    let yaml = serde_yaml::to_string(config)
        .map_err(|e| Status::internal(format!("failed to serialize the daemon config: {e}")))?;
    fs.write_atomic(path, yaml.as_bytes(), None).map_err(|e| {
        Status::internal(format!(
            "failed to replace {} with the updated config: {e}",
            path.display()
        ))
    })
}

#[async_trait]
impl DaemonConfigServiceTrait for DaemonConfigServiceImpl {
    async fn get_config(
        &self,
        request: Request<GetConfigRequest>,
    ) -> Result<Response<GetConfigResponse>, Status> {
        let request = request.into_inner();
        self.admit(&request.session_token)?;

        let config = self.config.lock().await;
        Ok(Response::new(GetConfigResponse {
            settings: Some(redacted_settings(&config)),
            // The path the daemon was started with, so the UI can name the file it is editing.
            // Empty when there is none, as the response's own contract says.
            config_path: self
                .config_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            // What the stored section means right now, as the attached tools report it —
            // eligibility, effective state and the projects that make them (`#app-debug` n1).
            app_debug_tools: self
                .app_debug
                .as_ref()
                .map(|tools| the_app_debug_status(tools)),
        }))
    }

    async fn update_config(
        &self,
        request: Request<UpdateConfigRequest>,
    ) -> Result<Response<UpdateConfigResponse>, Status> {
        let request = request.into_inner();
        self.admit(&request.session_token)?;
        let settings = request.settings.ok_or_else(|| {
            Status::invalid_argument("settings are required to update the config")
        })?;
        let path = self.writable_config_path()?;

        // Held across the validate-write-adopt sequence: two concurrent updates each merging onto
        // the configuration they read would leave the file and the running daemon disagreeing.
        let mut config = self.config.lock().await;
        // Validated before the file is touched, so a refused update leaves it untouched.
        let mut update = apply_update(&config, &settings)?;
        // The section is validated, audited and adopted by the tools themselves: a change from an
        // agent principal is refused, and so is turning the tools on while no project matches —
        // every refusal before the file is touched (`#app-debug` n1).
        if let Some(section) = settings.app_debug_tools {
            let tools = self.attached_app_debug()?;
            let caller = tools
                .callers()
                .resolve(&request.session_token)
                .await
                .ok_or_else(|| {
                    Status::unauthenticated(
                        "the session token does not resolve to a caller on this daemon",
                    )
                })?;
            let persisted = tools
                .apply_settings(&caller, the_requested_app_debug_tools(&section))
                .await
                .map_err(Status::from)?;
            update.config.app_debug_tools = Some(persisted);
        }
        // Only this file is written. It never carries a `users:` key (the mapping is never
        // serialised into it), and `UpdateConfig` writes no `users.yaml`: its wire message
        // carries no mapping, so first-login enrolment is that file's one writer. Serialised
        // against enrolment, so the two writers' files never interleave.
        update
            .config
            .users
            .while_rewriting_config_file(|| write_config(path, &update.config))?;
        let livekit = update.config.livekit.clone();
        *config = update.config;
        drop(config);

        if update.reconnect_common_room {
            self.common_room.reconfigure(livekit);
        }

        Ok(Response::new(UpdateConfigResponse {
            restart_required: update.restart_required,
        }))
    }

    async fn get_client_config(
        &self,
        request: Request<GetClientConfigRequest>,
    ) -> Result<Response<GetClientConfigResponse>, Status> {
        // Deliberately ungated, unlike every other method here. This is the payload that tells the
        // app there *is* a daemon to sign in to, so it is read before any session token exists — a
        // gate here would make a desktop webview unable to bootstrap. It is the same snapshot the
        // daemon already serves unauthenticated at `GET /api/config`, and it carries no secrets:
        // a LiveKit URL and room name, the agent allowlist, the debug mask and the instance id.
        // `session_token` stays on the request so a signed-in caller may send it; it is not read.
        let _ = request.into_inner();

        let config = self.config.lock().await;
        Ok(Response::new(GetClientConfigResponse {
            livekit_url: config.livekit.as_ref().and_then(|lk| lk.url.clone()),
            // Session rooms are joined per session, so the startup payload names none.
            livekit_room: None,
            common_room: config
                .livekit
                .as_ref()
                .and_then(|lk| lk.common_room.clone()),
            daemon_mode: Some(true),
            // The same allowlist rows the HTTP `/api/config` snapshot carries: config entries only,
            // because assistants come and go while the daemon runs and `ListAgents` is their live
            // source.
            allowed_agents: tddy_daemon_kernel_api::api::agent_list_mapping::agent_allowlist_rows(
                &config,
                &[],
            )
            .into_iter()
            .map(|row| ClientAllowedAgent {
                id: row.id,
                label: row.display_label,
            })
            .collect(),
            debug: config.debug.clone(),
            daemon_instance_id: Some(
                tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&config),
            ),
            // The operator's switch, so the page joins nothing this daemon is not in: the url and
            // room above name a room it *could* join, not one it does.
            livekit_enabled: Some(crate::config::LiveKitConfig::common_room_enabled(
                config.livekit.as_ref(),
            )),
            // The same capability `/api/config` carries, from the same function the common-room
            // advertisement reads — a desktop page has no HTTP origin to fetch that endpoint from,
            // and is exactly the deployment with no common room to learn it from instead.
            sandboxed_codebase:
                tddy_daemon_livekit::livekit_peer_discovery::sandboxed_codebase_support().map(
                    |support| SandboxedCodebaseSupport {
                        confines_filesystem: support.confines_filesystem,
                    },
                ),
            // The flow of the auth service this daemon registered, from the function that decided
            // which one to register — the same one `/api/config` is built from.
            auth_flow: tddy_daemon_auth::auth::github_auth_flow(&config)
                .map(|flow| flow.as_str().to_string()),
        }))
    }

    async fn get_integration_status(
        &self,
        request: Request<GetIntegrationStatusRequest>,
    ) -> Result<Response<GetIntegrationStatusResponse>, Status> {
        self.admit(&request.into_inner().session_token)?;
        let board = self.integration_status.as_ref().ok_or_else(|| {
            Status::failed_precondition(
                "this daemon was started without an integration status board",
            )
        })?;
        Ok(Response::new(GetIntegrationStatusResponse {
            integrations: board.snapshot().into_iter().map(wire_status).collect(),
        }))
    }
}
