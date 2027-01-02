// TODO(restructure): hand-moved — extract_method refused under #[async_trait]; see docs/dev/todo/2026-10-19-restructure-extract-method-refused-under-async-trait.md
//
// The bodies of the four host-target RPCs, moved out of the `#[async_trait]` impl byte for byte; the
// trait methods in `screen_sharing_service.rs` delegate here.
use super::bridge_lifecycle::{Remembering, SignIn};
use super::ScreenSharingServiceImpl;
use crate::bridge_config::{
    browser_livekit_url, host_bridge_identity, host_bridge_key, host_livekit_room,
    host_target_as_bridge_target, host_target_to_proto, prepare_bridge, screenshare_track_name,
    PreparedBridge,
};
use crate::x11vnc::X11VNC_HOST;
use crate::BridgeStarted;
use tddy_daemon_kernel_config::{resolve_x11vnc_binary_path, DaemonConfig, ScreenSharingConfig};
use tddy_host_service_api::api::host_desktop_targets::HostDesktopTarget;
use tddy_rpc::{Code, Request, Response, Status};
use tddy_service_interface::proto::screen_sharing::{
    AddHostTargetRequest, AddHostTargetResponse, DesktopAuthMethod, DesktopCredentialAnswer,
    ListHostTargetsRequest, ListHostTargetsResponse, Protocol, StartHostStreamRequest,
    StartStreamResponse, StopHostStreamRequest, StopHostStreamResponse,
};

/// Whose sign-in to which host desktop a bridge start is settling in the vault.
struct SignedInDesktop<'a> {
    operator: &'a str,
    daemon_instance_id: &'a str,
    target_id: &'a str,
}

/// The device an iOS Simulator target streams, refused unless it names one on this Mac. Every
/// other protocol carries no device.
fn ios_simulator_device(req: &AddHostTargetRequest) -> Result<Option<String>, Status> {
    if req.protocol != Protocol::IosSimulator as i32 {
        return Ok(None);
    }
    if !matches!(req.host.as_str(), "127.0.0.1" | "::1" | "localhost") {
        return Err(Status::invalid_argument(format!(
            "an iOS Simulator is bridged only on the Mac that runs it, not at {}",
            req.host
        )));
    }
    if req.device_id.is_empty() {
        return Err(Status::invalid_argument(
            "an iOS Simulator target must name a device udid",
        ));
    }
    Ok(Some(req.device_id.clone()))
}

impl ScreenSharingServiceImpl {
    pub(crate) async fn list_host_targets_impl(
        &self,
        request: Request<ListHostTargetsRequest>,
    ) -> Result<Response<ListHostTargetsResponse>, Status> {
        let req = request.into_inner();
        self.require_user(&req.session_token)?;
        let scope = self.require_host_scope()?;

        let targets = scope
            .targets
            .list(&req.daemon_instance_id)
            .map_err(Status::internal)?;

        Ok(Response::new(ListHostTargetsResponse {
            targets: targets.iter().map(host_target_to_proto).collect(),
        }))
    }

    pub(crate) async fn add_host_target_impl(
        &self,
        request: Request<AddHostTargetRequest>,
    ) -> Result<Response<AddHostTargetResponse>, Status> {
        let req = request.into_inner();
        self.require_user(&req.session_token)?;
        let scope = self.require_host_scope()?;

        // Refused rather than wrapped: proto has no 16-bit integer, so a port past 65535 arrives
        // here intact and a cast would quietly attach a desktop to some other port entirely.
        let port = u16::try_from(req.port).map_err(|_| {
            Status::invalid_argument(format!(
                "{} is not a port a desktop can listen on",
                req.port
            ))
        })?;

        let device = ios_simulator_device(&req)?;

        // No password field, and none accepted: a host desktop's password is prompted when it is
        // opened, never stored beside the address of the machine it opens.
        let target_id = scope
            .targets
            .add(
                &req.daemon_instance_id,
                HostDesktopTarget {
                    // Assigned by the store; whatever is sent here would be overwritten.
                    target_id: String::new(),
                    label: req.label,
                    host: req.host,
                    port,
                    protocol: req.protocol,
                    username: req.username,
                    display: req.x11_display,
                    device,
                },
            )
            .map_err(Status::internal)?;

        Ok(Response::new(AddHostTargetResponse { target_id }))
    }

    /// Starts a bridge for a host-scoped target, returning the same coordinates the session-scoped
    /// call does — the browser overlay already consumes exactly those fields.
    pub(crate) async fn start_host_stream_impl(
        &self,
        request: Request<StartHostStreamRequest>,
    ) -> Result<Response<StartStreamResponse>, Status> {
        let req = request.into_inner();
        let operator = self.require_user(&req.session_token)?;
        let scope = self.require_host_scope()?;
        let config = self.require_config()?;

        let target = find_host_target(&req, scope)?;

        let livekit_room = host_livekit_room(config)?;
        let bridge_identity = host_bridge_identity(&req.daemon_instance_id, &req.target_id);
        let track_name = screenshare_track_name(&req.target_id);

        // Settled before anybody is asked for a secret. A desktop this host cannot bridge — no
        // LiveKit to publish through, no protocol to speak — is refused here, so an operator is
        // never made to type a password into a dialog for a stream that could not have started.
        let prepared = prepare_bridge(
            config,
            &host_target_as_bridge_target(&target),
            // The account is the operator's answer, which is not known until they have been asked.
            String::new(),
            &bridge_identity,
            &track_name,
            &livekit_room,
            &*self.room_tokens,
        )
        .map_err(Status::failed_precondition)?;

        // Remembered, or asked for: the operator's own vault is the only place on this host a
        // desktop's credential is ever kept, and only when they said so. Otherwise it is read once
        // from the answer, handed to the bridge over its stdin, and dropped when this call returns.
        let sign_in = if target.protocol == Protocol::IosSimulator as i32 {
            // A simulator has no sign-in: the bridge reads a window on this Mac, so nobody is asked.
            SignIn {
                answer: DesktopCredentialAnswer {
                    method: DesktopAuthMethod::None as i32,
                    ..Default::default()
                },
                remembering: Remembering::Nothing,
            }
        } else {
            self.desktop_credential_for(scope, &operator, &req.daemon_instance_id, &target)
                .await?
        };

        // Reported: these coordinates tell a browser to mount an overlay on a room, and a bridge that
        // never joined it leaves the operator watching nothing having already typed a secret. The
        // size is the one the bridge measured, so input lands where the operator aimed.
        let started = self
            .start_bridge_for_desktop(req, operator, config, target, prepared, sign_in)
            .await?;

        Ok(Response::new(StartStreamResponse {
            livekit_room,
            livekit_url: browser_livekit_url(config),
            bridge_identity,
            track_name,
            width: started.width,
            height: started.height,
        }))
    }

    async fn start_bridge_for_desktop(
        &self,
        req: StartHostStreamRequest,
        operator: String,
        config: &DaemonConfig,
        target: HostDesktopTarget,
        mut prepared: PreparedBridge,
        sign_in: SignIn,
    ) -> Result<BridgeStarted, Status> {
        let bridge_key = host_bridge_key(&req.daemon_instance_id, &req.target_id);
        // An X11 display has no VNC server until one is started for it, and it is started before the
        // bridge so the bridge has something to connect to.
        if let Some(display) = target.display {
            self.serve_x11_display_to_the_bridge(&mut prepared, &bridge_key, display, config)
                .await?;
        }
        let desktop = SignedInDesktop {
            operator: &operator,
            daemon_instance_id: &req.daemon_instance_id,
            target_id: &req.target_id,
        };
        let started = self
            .start_signed_in_bridge(prepared, bridge_key, sign_in, &desktop)
            .await?;
        Ok(started)
    }

    /// Sign `prepared` in as `sign_in` says and spawn it under `bridge_key`, settling the vault
    /// with what the desktop made of the credential.
    ///
    /// A remembered credential the desktop refuses is marked refused; an answer the operator asked
    /// to remember is written only once the desktop has accepted it. Anything else is kept nowhere.
    async fn start_signed_in_bridge(
        &self,
        prepared: PreparedBridge,
        bridge_key: String,
        sign_in: SignIn,
        desktop: &SignedInDesktop<'_>,
    ) -> Result<BridgeStarted, Status> {
        let remembering = sign_in.remembering;
        // Held only until the desktop has answered: written to the vault if it accepts the sign-in.
        let to_remember = (remembering == Remembering::AfterStart).then(|| sign_in.answer.clone());
        let prepared = prepared.for_credentials(sign_in.answer);
        let started = match self.spawn_host_bridge(prepared, bridge_key).await {
            Ok(started) => started,
            Err(status) => {
                if remembering == Remembering::AlreadyRemembered
                    && status.code == Code::Unauthenticated
                {
                    self.mark_remembered_desktop_refused(
                        desktop.operator,
                        desktop.daemon_instance_id,
                        desktop.target_id,
                    );
                }
                return Err(status);
            }
        };
        if let Some(answer) = to_remember {
            self.remember_accepted_desktop_credential(
                desktop.operator,
                desktop.daemon_instance_id,
                desktop.target_id,
                &answer,
            );
        }
        Ok(started)
    }

    /// Start an x11vnc for `display` under `bridge_key` and point `prepared` at it.
    async fn serve_x11_display_to_the_bridge(
        &self,
        prepared: &mut PreparedBridge,
        bridge_key: &str,
        display: u32,
        config: &DaemonConfig,
    ) -> Result<(), Status> {
        // A reopen stops the old bridge *before* its x11vnc. Stopping the x11vnc first makes the
        // old bridge lose its VNC server and exit on its own while its key still names it, and
        // its reaper then stops whatever x11vnc the key has by then — the one being started
        // here. Forgotten first, the old bridge's exit no longer reaches the new x11vnc.
        self.terminate_bridge(bridge_key).await;
        let x11vnc = self
            .x11vnc
            .start(
                bridge_key,
                &resolve_x11vnc_binary_path(&screen_sharing_of(config)),
                display,
            )
            .await?;
        prepared.spawn_config.host = X11VNC_HOST.to_string();
        prepared.spawn_config.port = x11vnc.port;
        Ok(())
    }

    /// Spawn a host-scoped bridge, stopping any x11vnc started for it when the spawn fails.
    async fn spawn_host_bridge(
        &self,
        prepared: PreparedBridge,
        bridge_key: String,
    ) -> Result<BridgeStarted, Status> {
        match self.spawn_bridge(prepared, bridge_key.clone()).await {
            Ok(started) => Ok(started),
            Err(status) => {
                // A start that failed leaves no x11vnc behind; stopping a key with none is a no-op.
                self.x11vnc.stop(&bridge_key).await;
                Err(status)
            }
        }
    }

    /// The desktop accepted a credential the operator asked to remember: seal it in their vault.
    ///
    /// Failing to write it does not fail the start. The stream is already up, the operator is
    /// watching it, and stopping it would throw away a working sign-in to report a vault problem;
    /// so the failure is logged — naming the desktop, never the secret — and the next open simply
    /// asks again.
    fn remember_accepted_desktop_credential(
        &self,
        operator: &str,
        daemon_instance_id: &str,
        target_id: &str,
        answer: &DesktopCredentialAnswer,
    ) {
        let Some(remembered) = self.remembered_desktop_credentials() else {
            log::error!(
                target: "tddy_screen_sharing",
                "could not remember the credential for {daemon_instance_id}:{target_id}: no credential store is wired"
            );
            return;
        };
        if let Err(error) = remembered.remember(operator, daemon_instance_id, target_id, answer) {
            log::error!(
                target: "tddy_screen_sharing",
                "could not remember the credential for {daemon_instance_id}:{target_id}: {error:?}"
            );
        }
    }

    /// The desktop refused a credential held in the operator's vault: keep it, but never use it
    /// again until the operator replaces it.
    ///
    /// Failing to record that must not replace the refusal the operator is about to be shown, so it
    /// is logged: the next open would use the refused credential once more and be refused again.
    fn mark_remembered_desktop_refused(
        &self,
        operator: &str,
        daemon_instance_id: &str,
        target_id: &str,
    ) {
        let Some(remembered) = self.remembered_desktop_credentials() else {
            return;
        };
        if let Err(error) = remembered.mark_refused(operator, daemon_instance_id, target_id) {
            log::error!(
                target: "tddy_screen_sharing",
                "could not mark the refused credential for {daemon_instance_id}:{target_id} as refused: {error:?}"
            );
        }
    }

    pub(crate) async fn stop_host_stream_impl(
        &self,
        request: Request<StopHostStreamRequest>,
    ) -> Result<Response<StopHostStreamResponse>, Status> {
        let req = request.into_inner();
        self.require_user(&req.session_token)?;
        // Checked here as it is on every other host-scoped call: a daemon that serves no host
        // desktops cannot have been holding one open, and `ok: true` for a stop it could not have
        // performed tells the browser to tear down an overlay over a bridge still running.
        self.require_host_scope()?;

        let bridge_key = host_bridge_key(&req.daemon_instance_id, &req.target_id);
        self.terminate_bridge(&bridge_key).await;
        self.x11vnc.stop(&bridge_key).await;

        Ok(Response::new(StopHostStreamResponse { ok: true }))
    }
}

fn find_host_target(
    req: &StartHostStreamRequest,
    scope: &super::HostScope,
) -> Result<HostDesktopTarget, Status> {
    let target = scope
        .targets
        .list(&req.daemon_instance_id)
        .map_err(Status::internal)?
        .into_iter()
        .find(|t| t.target_id == req.target_id)
        .ok_or_else(|| {
            Status::not_found(format!(
                "host {} has no desktop target {}",
                req.daemon_instance_id, req.target_id
            ))
        })?;
    Ok(target)
}

/// The daemon's `screen_sharing:` block, or the defaults of one when it has none.
fn screen_sharing_of(config: &DaemonConfig) -> ScreenSharingConfig {
    config.screen_sharing.clone().unwrap_or_default()
}
