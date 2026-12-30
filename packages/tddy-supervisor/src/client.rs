//! Client for the privileged surface.
//!
//! Lives in the supervisor crate rather than in `tddy-daemon` so that the supervisor's own
//! acceptance tests and the daemon exercise the same code against the same socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use prost::Message;
use tddy_rpc::{RpcMessage, RpcResult, RpcService, Status};
use tddy_stdio_contract::StdioClient;
use tddy_supervisor_api::api::streamed::{SpawnStreamedRequest, StreamedEvent, StreamedEvents};
use tokio::task::JoinHandle;

use crate::error::SupervisorError;
use crate::proto::supervisor as wire;
use crate::protocol;
use crate::request::{
    CreateScopeRequest, ScopeHandle, SessionStatus, SpawnPtyRequest, SpawnRelayedRequest,
    SpawnSandboxRequest, SpawnSessionRequest, SpawnedProcess,
};
use crate::server::SERVICE_NAME;
use crate::service::ServiceStatus;

/// How long a unary call to the supervisor waits for its answer before it fails
/// [`SupervisorError::Unavailable`], naming the method. Every unary call on the privileged surface
/// is a bounded piece of work on the supervisor's side (a fork, a cgroup write, a status read), so a
/// call that has not answered in this long is talking to a supervisor that will not answer.
pub const SUPERVISOR_CALL_DEADLINE: Duration = Duration::from_secs(60);

/// How long a supervised clone waits for its first event, and then for each next one, before it
/// fails [`SupervisorError::Unavailable`]. git reports progress continuously while it transfers, so
/// a stream this quiet is a supervisor (or a git) that has stopped, not a slow clone.
pub const SUPERVISOR_CLONE_PROGRESS_DEADLINE: Duration = Duration::from_secs(300);

/// A connection to a running supervisor's unix socket.
pub struct SupervisorClient {
    socket_path: PathBuf,
    transport: Arc<dyn StdioClient>,
    /// [`SUPERVISOR_CALL_DEADLINE`] unless a test shortened it ([`Self::with_call_deadline`]).
    call_deadline: Duration,
    /// [`SUPERVISOR_CLONE_PROGRESS_DEADLINE`] unless a test shortened it
    /// ([`Self::with_clone_progress_deadline`]).
    clone_progress_deadline: Duration,
    /// Drives the framed read/write loop for this connection. Shared with the stream of a call that
    /// outlives the client ([`SupervisorClient::spawn_streamed`]).
    connection: Arc<Connection>,
}

/// The task driving a connection's read/write loop, aborted when the last holder lets go so a
/// short-lived client does not leave the connection open on the supervisor.
struct Connection(JoinHandle<()>);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl std::fmt::Debug for SupervisorClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SupervisorClient")
            .field("socket_path", &self.socket_path)
            .finish_non_exhaustive()
    }
}

impl SupervisorClient {
    /// Connect to the supervisor listening on `socket_path`.
    ///
    /// Fails with [`SupervisorError::Unavailable`] when the socket is absent or refuses the
    /// connection. There is no retry and no fallback: a caller that cannot reach the supervisor
    /// must surface that, never quietly do the work itself with less isolation.
    pub async fn connect(socket_path: &Path) -> Result<SupervisorClient, SupervisorError> {
        let stream = tokio::net::UnixStream::connect(socket_path)
            .await
            .map_err(|error| SupervisorError::Unavailable {
                message: format!("{}: {error}", socket_path.display()),
            })?;

        let (reader, writer) = stream.into_split();
        // The supervisor never calls back into its callers, so the service hosted for the inbound
        // direction refuses everything rather than pretending to offer a surface.
        // Looked up only once the socket has answered, so a missing supervisor is reported as
        // itself.
        let framing = crate::stdio_framing().map_err(|error| SupervisorError::Unavailable {
            message: format!("{}: {error}", socket_path.display()),
        })?;
        let connection = framing.open(
            Box::new(reader),
            Box::new(writer),
            Arc::new(NoInboundService),
            tddy_rpc::RequestTransport::UnixSocket,
        );
        Ok(SupervisorClient {
            socket_path: socket_path.to_path_buf(),
            transport: connection.client,
            call_deadline: SUPERVISOR_CALL_DEADLINE,
            clone_progress_deadline: SUPERVISOR_CLONE_PROGRESS_DEADLINE,
            connection: Arc::new(Connection(tokio::spawn(connection.run))),
        })
    }

    /// This client with unary calls bounded by `deadline` instead of [`SUPERVISOR_CALL_DEADLINE`].
    pub fn with_call_deadline(mut self, deadline: Duration) -> SupervisorClient {
        self.call_deadline = deadline;
        self
    }

    /// This client with a clone's first event, and each one after it, bounded by `deadline` instead
    /// of [`SUPERVISOR_CLONE_PROGRESS_DEADLINE`].
    pub fn with_clone_progress_deadline(mut self, deadline: Duration) -> SupervisorClient {
        self.clone_progress_deadline = deadline;
        self
    }

    /// Socket this client is connected to.
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    /// Every declared service and its current state, in declaration order.
    pub async fn list_services(&self) -> Result<Vec<ServiceStatus>, SupervisorError> {
        let response: wire::ListServicesResponse = self
            .call("ListServices", wire::ListServicesRequest {})
            .await?;
        response
            .services
            .into_iter()
            .map(|status| {
                protocol::service_status_from_wire(status).map_err(protocol::error_from_status)
            })
            .collect()
    }

    /// State of one declared service.
    pub async fn service_status(&self, name: &str) -> Result<ServiceStatus, SupervisorError> {
        self.list_services()
            .await?
            .into_iter()
            .find(|status| status.name == name)
            .ok_or_else(|| SupervisorError::NotFound {
                name: name.to_string(),
            })
    }

    /// Start a declared service that is stopped or has been given up on.
    pub async fn start_service(&self, name: &str) -> Result<ServiceStatus, SupervisorError> {
        let status: wire::ServiceStatus = self
            .call(
                "StartService",
                wire::ServiceRef {
                    name: name.to_string(),
                },
            )
            .await?;
        protocol::service_status_from_wire(status).map_err(protocol::error_from_status)
    }

    /// Stop a declared service and suppress its restart policy.
    pub async fn stop_service(&self, name: &str) -> Result<ServiceStatus, SupervisorError> {
        let status: wire::ServiceStatus = self
            .call(
                "StopService",
                wire::ServiceRef {
                    name: name.to_string(),
                },
            )
            .await?;
        protocol::service_status_from_wire(status).map_err(protocol::error_from_status)
    }

    /// Spawn an allowlisted tool as an allowlisted OS user.
    pub async fn spawn_session(
        &self,
        request: SpawnSessionRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        let spawned: wire::SpawnedProcess = self
            .call("SpawnSession", protocol::spawn_session_to_wire(request)?)
            .await?;
        Ok(protocol::spawned_process_from_wire(spawned))
    }

    /// Spawn an allowlisted coding-agent harness as an allowlisted OS user, its stdio relayed over
    /// the unix socket `request.relay_socket`, which the caller must already be listening on.
    pub async fn spawn_relayed(
        &self,
        request: SpawnRelayedRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        let spawned: wire::SpawnedProcess = self
            .call("SpawnRelayed", protocol::spawn_relayed_to_wire(request)?)
            .await?;
        Ok(protocol::spawned_process_from_wire(spawned))
    }

    /// Spawn a binary as an allowlisted OS user attached to a supervisor-allocated PTY, handing
    /// the master descriptor back over `request.pty_socket` via `SCM_RIGHTS`.
    pub async fn spawn_pty(
        &self,
        request: SpawnPtyRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        let spawned: wire::SpawnedProcess = self
            .call("SpawnPty", protocol::spawn_pty_to_wire(request)?)
            .await?;
        Ok(protocol::spawned_process_from_wire(spawned))
    }

    /// Spawn an allowlisted tool as an allowlisted OS user, jailed.
    pub async fn spawn_sandbox(
        &self,
        request: SpawnSandboxRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        let spawned: wire::SpawnedProcess = self
            .call("SpawnSandbox", protocol::spawn_sandbox_to_wire(request)?)
            .await?;
        Ok(protocol::spawned_process_from_wire(spawned))
    }

    /// Liveness and exit code of a session this supervisor spawned.
    ///
    /// A pid the supervisor did not spawn is refused rather than reported on: answering would turn
    /// the privileged surface into a way to probe arbitrary processes on the host.
    pub async fn session_status(&self, pid: u32) -> Result<SessionStatus, SupervisorError> {
        let status: wire::SessionStatus =
            self.call("SessionStatus", wire::SessionRef { pid }).await?;
        protocol::session_status_from_wire(status).map_err(protocol::error_from_status)
    }

    /// Stop a session: `SIGTERM` to its process group, then `SIGKILL` after the grace period.
    ///
    /// Returns the session's state as of the request, so a caller that stops an already-exited
    /// session learns that rather than being told the stop failed. The exit itself is observed by
    /// polling [`Self::session_status`].
    pub async fn stop_session(&self, pid: u32) -> Result<SessionStatus, SupervisorError> {
        let status: wire::SessionStatus =
            self.call("StopSession", wire::SessionRef { pid }).await?;
        protocol::session_status_from_wire(status).map_err(protocol::error_from_status)
    }

    /// Deliver `signal` to a session this supervisor spawned — see `SignalSession` in
    /// `supervisor.proto`. Refused, without disclosure, for a pid it never spawned.
    pub async fn signal_session(
        &self,
        pid: u32,
        signal: i32,
    ) -> Result<SessionStatus, SupervisorError> {
        let status: wire::SessionStatus = self
            .call(
                "SignalSession",
                wire::SignalSessionRequest {
                    session: Some(wire::SessionRef { pid }),
                    signal,
                },
            )
            .await?;
        protocol::session_status_from_wire(status).map_err(protocol::error_from_status)
    }

    /// Spawn a binary as an OS user and stream its stderr — see `SpawnStreamed` in
    /// `supervisor.proto`.
    ///
    /// The first event is `Started{pid}`, then one `Line` per line the child wrote to stderr, and
    /// the stream ends after `Exited`. A request the supervisor refuses fails *this call*, before any
    /// event. The stream keeps the connection open: it outlives this client, and dropping the
    /// receiver closes the connection, which stops the child.
    pub async fn spawn_streamed(
        &self,
        request: SpawnStreamedRequest,
    ) -> Result<StreamedEvents, SupervisorError> {
        let payload = protocol::spawn_streamed_to_wire(request)?.encode_to_vec();
        self.open_event_stream("SpawnStreamed", payload).await
    }

    /// Open a server stream and hand back its events, bounded by the progress deadline: opening it
    /// and its first event share one deadline, and every later gap gets one of its own.
    async fn open_event_stream(
        &self,
        method: &'static str,
        payload: Vec<u8>,
    ) -> Result<StreamedEvents, SupervisorError> {
        let deadline = self.clone_progress_deadline;
        // Opening the stream and receiving its first event share one deadline: a clone that has not
        // produced its first event within it is not going to.
        let first_event_by = tokio::time::Instant::now() + deadline;
        let mut frames = tokio::time::timeout_at(
            first_event_by,
            self.transport
                .call_server_stream(SERVICE_NAME, method, payload),
        )
        .await
        .map_err(|_elapsed| went_silent(method, deadline))?
        .map_err(protocol::error_from_status)?;
        // A refusal is the stream's first and only item, so it is read here rather than handed to
        // the caller as an event it might forget to look at.
        let first = match tokio::time::timeout_at(first_event_by, frames.recv()).await {
            Ok(Some(Ok(bytes))) => decode_event(method, &bytes)?,
            Ok(Some(Err(status))) => return Err(protocol::error_from_status(status)),
            Ok(None) => {
                return Err(SupervisorError::Unavailable {
                    message: format!(
                        "the supervisor closed the connection before answering {method}"
                    ),
                })
            }
            Err(_elapsed) => return Err(went_silent(method, deadline)),
        };

        let (events, receiver) = tokio::sync::mpsc::channel(64);
        let connection = Arc::clone(&self.connection);
        // Owns the connection's guard and the transport, so the stream outlives `self`.
        let transport = Arc::clone(&self.transport);
        forward_frames(
            method, deadline, frames, first, events, connection, transport,
        );
        Ok(receiver)
    }

    /// Create a cgroup v2 scope with limits clamped to policy ceilings.
    pub async fn create_scope(
        &self,
        request: CreateScopeRequest,
    ) -> Result<ScopeHandle, SupervisorError> {
        let scope: wire::ScopeHandle = self
            .call("CreateScope", protocol::create_scope_to_wire(request))
            .await?;
        Ok(protocol::scope_handle_from_wire(scope))
    }

    /// Move an existing pid into a scope.
    pub async fn attach_pid(&self, scope: &str, pid: u32) -> Result<(), SupervisorError> {
        let _: wire::AttachPidResponse = self
            .call(
                "AttachPid",
                wire::AttachPidRequest {
                    scope: scope.to_string(),
                    pid,
                },
            )
            .await?;
        Ok(())
    }

    /// Remove a scope directory once its session has ended.
    pub async fn destroy_scope(&self, scope: &str) -> Result<(), SupervisorError> {
        let _: wire::DestroyScopeResponse = self
            .call(
                "DestroyScope",
                wire::ScopeRef {
                    name: scope.to_string(),
                },
            )
            .await?;
        Ok(())
    }

    async fn call<Req: Message, Res: Message + Default>(
        &self,
        method: &str,
        request: Req,
    ) -> Result<Res, SupervisorError> {
        // Expiry drops the call, which leaves its pending entry in the transport's engine until a
        // reply for that request id arrives or the connection closes.
        let answered = tokio::time::timeout(
            self.call_deadline,
            self.transport
                .call_unary(SERVICE_NAME, method, request.encode_to_vec()),
        )
        .await
        .map_err(|_elapsed| went_silent(method, self.call_deadline))?;
        let bytes = answered.map_err(protocol::error_from_status)?;
        Res::decode(&bytes[..]).map_err(|error| SupervisorError::OperationFailed {
            message: format!("could not decode the supervisor's reply to {method}: {error}"),
        })
    }
}

fn forward_frames(
    method: &'static str,
    deadline: Duration,
    mut frames: tokio::sync::mpsc::Receiver<Result<Vec<u8>, Status>>,
    first: Option<StreamedEvent>,
    events: tokio::sync::mpsc::Sender<Result<StreamedEvent, SupervisorError>>,
    connection: Arc<Connection>,
    transport: Arc<dyn StdioClient>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let _keep_alive = (connection, transport);
        if let Some(first) = first {
            if events.send(Ok(first)).await.is_err() {
                return;
            }
        }
        loop {
            let frame = match tokio::time::timeout(deadline, frames.recv()).await {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                Err(_elapsed) => {
                    // Silence ends the stream with the failure as its last item: nothing after
                    // a gap this long can be trusted to be the rest of the clone.
                    let _ = events.send(Err(went_silent(method, deadline))).await;
                    break;
                }
            };
            let decoded = match frame {
                Ok(bytes) => decode_event(method, &bytes),
                Err(status) => Err(protocol::error_from_status(status)),
            };
            // A frame that reports nothing still arrived in time; it is just not passed on.
            let Some(event) = decoded.transpose() else {
                continue;
            };
            if events.send(event).await.is_err() {
                break;
            }
        }
    })
}

/// The failure of a call or a clone event that the supervisor did not answer within `deadline`.
fn went_silent(method: &str, deadline: Duration) -> SupervisorError {
    SupervisorError::Unavailable {
        message: format!("the supervisor sent nothing for {method} within {deadline:?}"),
    }
}

/// One frame of an event stream; `None` for a frame that reports no event.
fn decode_event(method: &str, bytes: &[u8]) -> Result<Option<StreamedEvent>, SupervisorError> {
    wire::StreamedEvent::decode(bytes)
        .map(protocol::streamed_event_from_wire)
        .map_err(|error| SupervisorError::OperationFailed {
            message: format!("could not decode the supervisor's {method} event: {error}"),
        })
}

/// The inbound half of a client connection. The supervisor issues no requests to its callers, so
/// anything arriving here is a protocol error rather than something to dispatch.
struct NoInboundService;

#[async_trait]
impl RpcService for NoInboundService {
    async fn handle_rpc(&self, service: &str, method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented(format!(
            "a supervisor client hosts no services (got {service}/{method})"
        ))))
    }
}
