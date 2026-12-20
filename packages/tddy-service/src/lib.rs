//! tddy-service: Service definitions and implementations for tddy-coder.
//!
//! Exposes TddyRemote service for programmatic control via bidirectional streaming:
//! clients send UserIntent, receive PresenterView events.
//! Also provides EchoServiceImpl and TerminalServiceVirtualTui for LiveKit/gRPC terminal streaming.

// The tonic adapters `tddy-codegen` emits convert a refusal through `to_tonic_status` /
// `to_rpc_status` reached as `tddy_service::…`, which is the one such pair in the workspace and
// deliberately not configurable. Adapters generated *into this crate* — node 7's two — therefore
// need the crate to be nameable from inside itself.
extern crate self as tddy_service;

pub mod acp_replay;
mod auth_redacted_debug;
pub mod codex_oauth_scan;
pub mod codex_oauth_validate;
pub mod convert;
pub mod convert_acp;
pub mod echo_service;
pub mod loopback_tunnel_service;
pub mod observer_service;
mod operator_prompts_redacted_debug;
pub mod participant_identity;
pub mod presenter_intent_service;
pub mod reflection_service;
pub mod service;
pub mod service_acp;
pub mod service_coordinates;
pub mod session_activity;
pub mod session_agents;
pub mod subagent_conversation_replay;
pub mod terminal_service;
pub mod token_service;
pub mod tonic_status;
pub mod worktree_activity;

pub use codex_oauth_scan::{
    CodexOAuthDetected, CodexOAuthPending, CodexOAuthSession, CodexOAuthSessionState,
};
pub use convert::{client_message_to_intent, event_to_server_message, snapshot_replay_messages};
pub use echo_service::{create_echo_bridge, EchoServiceImpl};
pub use loopback_tunnel_service::LoopbackTunnelServiceImpl;
pub use observer_service::PresenterObserverService;
pub use participant_identity::{
    may_be_daemon_discovery_identity, RESERVED_DAEMON_IDENTITY_PREFIX,
    SCREEN_SHARE_HOST_IDENTITY_PREFIX, SPLIT_AGENT_IDENTITY_PREFIX,
};
pub use presenter_intent_service::PresenterIntentService;
pub use proto::acp::{AcpService, AcpServiceServer};
pub use proto::actions::ActionServiceServer;
pub use proto::activity::ActivityServiceServer;
pub use proto::auth::{AuthServiceServer, LiveKitTokenServiceServer};
pub use proto::bsp::BspServiceServer;
pub use proto::catalog::CatalogServiceServer;
pub use proto::code_navigation::CodeNavigationServiceServer;
pub use proto::demo_vm::DemoVmServiceServer;
pub use proto::exec_tools::ExecToolServiceServer;
pub use proto::host::HostServiceServer;
pub use proto::livekit::LiveKitServiceServer;
pub use proto::local_token::LocalTokenServiceServer;
pub use proto::loopback_tunnel::LoopbackTunnelServiceServer;
pub use proto::models::{ModelRegistryService, ModelRegistryServiceServer};
pub use proto::operator_prompts::OperatorPromptServiceServer;
pub use proto::project::ProjectServiceServer;
pub use proto::reflection::ServerReflectionServer;
pub use proto::remote::TddyRemoteServer;
pub use proto::remote_git::RemoteGitServiceServer;
pub use proto::screen_sharing::ScreenSharingServiceServer;
pub use proto::session::SessionServiceServer;
pub use proto::session_admission::SessionAdmissionServiceServer;
pub use proto::session_agents_svc::SessionAgentServiceServer;
pub use proto::session_files::SessionFilesServiceServer;
pub use proto::tasks::TaskServiceServer;
pub use proto::terminal::TerminalServiceServer;
pub use proto::test::{EchoServiceServer, EchoServiceTonicAdapter};
pub use proto::token::{TokenServiceServer, TokenServiceTonicAdapter};
pub use proto::vm::VmServiceServer;
pub use proto::work_queue::WorkQueueServiceServer;
pub use proto::worktree::WorktreeServiceServer;
pub use reflection_service::{
    reflection_entry_from, reflection_entry_from_with_supplements, ServerReflectionImpl,
};
pub use service::{session_view_adapter_surface, TddyRemoteService};
pub use service_acp::TddyAcpService;
pub use service_coordinates::SESSION_FILES_SERVICE;
pub use tddy_rpc::Status;
pub use terminal_service::{
    start_virtual_tui_session, TerminalServiceVirtualTui, VirtualTuiSession,
};
pub use token_service::{SessionTokenAuthenticator, TokenProvider, TokenServiceImpl};
pub use tonic_status::{to_rpc_status, to_tonic_status};

pub mod gen {
    tonic::include_proto!("tddy.v1");
}

pub mod proto {
    pub mod test {
        include!(concat!(env!("OUT_DIR"), "/test.rs"));
    }
    pub mod terminal {
        include!(concat!(env!("OUT_DIR"), "/terminal.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod token {
        include!(concat!(env!("OUT_DIR"), "/token.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod auth {
        include!(concat!(env!("OUT_DIR"), "/auth.rs"));
    }
    /// `AccountsService`: what a person can see and curate in the credential store. Served from
    /// `tddy-accounts` over the vault `tddy-credentials` seals. Carries no secret in any message —
    /// see `accounts.proto`.
    #[allow(unused_imports, unused_variables)]
    pub mod accounts {
        include!(concat!(env!("OUT_DIR"), "/accounts.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    /// `HostService`: the durable host registry, tooling probes, telemetry, prompts and ssh keys.
    ///
    /// Split out of [`connection`] by `#unbundle` node 1. It imports nothing from `connection` and
    /// needs no shared types file, because the closure of messages its eight methods reach shares
    /// **nothing** with any method that stayed behind — established by walking the field types
    /// rather than assumed.
    pub mod host {
        include!(concat!(env!("OUT_DIR"), "/host.rs"));
    }
    /// `WorktreeService`: listing worktrees per project, their disk usage, their lifecycle, and
    /// browsing and reading the files inside one.
    pub mod worktree {
        include!(concat!(env!("OUT_DIR"), "/worktree.rs"));
    }
    /// `CodeNavigationService`: definition, references and hover over a session's worktree,
    /// answered by the warm code-intelligence index.
    pub mod code_navigation {
        include!(concat!(env!("OUT_DIR"), "/code_navigation.rs"));
    }
    /// `LiveKitService`: which rooms this daemon can see, and who is in them. Split out of
    /// [`connection`] by `#unbundle` node 4; its 12 messages overlap nothing that stayed.
    pub mod livekit {
        include!(concat!(env!("OUT_DIR"), "/livekit.rs"));
    }
    /// The types more than one service needs. Created by `#unbundle` node 6 for exactly one enum,
    /// `HostDocumentScope` — see `proto/types.proto` for why it is not larger.
    #[allow(unused_imports, unused_variables)]
    pub mod types {
        include!(concat!(env!("OUT_DIR"), "/types.rs"));
    }
    /// `SessionFilesService`: workflow files, agent context sync, uploads, staged attachments and
    /// host documents. Split out of [`connection`] by `#unbundle` node 6.
    #[allow(unused_imports, unused_variables)]
    pub mod session_files {
        include!(concat!(env!("OUT_DIR"), "/session_files.rs"));
    }
    /// `SessionAgentService`: the roster of agents attached to a session, and the conversations held
    /// with them. Split out of [`connection`] by `#unbundle` node 7.
    #[allow(unused_imports, unused_variables)]
    pub mod session_agents_svc {
        include!(concat!(env!("OUT_DIR"), "/session_agents.rs"));
    }
    /// `ActivityService`: agent activity, session status, notifications and ACP transcript replay.
    #[allow(unused_imports, unused_variables)]
    pub mod activity {
        include!(concat!(env!("OUT_DIR"), "/activity.rs"));
    }
    /// Tonic-generated gRPC / Connect-HTTP server and client for `session_agents.proto`, sharing
    /// [`session_agents_svc`]'s message types via `extern_path`.
    ///
    /// In its own module because tonic-build emits a `SessionAgentService` trait of its own: the
    /// two flavors share the proto's name and would collide in one namespace. The generated
    /// `SessionAgentServiceTonicAdapter` beside the tddy-rpc trait reaches this one through
    /// `session_agent_service_server::SessionAgentService`, which is what lets the daemon serve one
    /// implementation on its local Unix socket and on every other transport at once.
    pub mod tonic_session_agents {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(
            env!("OUT_DIR"),
            "/tonic_session_agents/session_agents.rs"
        ));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `activity.proto`. Same shape and
    /// same reason as [`tonic_session_agents`].
    pub mod tonic_activity {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_activity/activity.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `livekit.proto`. Family T on the
    /// local Unix socket uses the generated [`livekit::LiveKitServiceTonicAdapter`].
    pub mod tonic_livekit {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_livekit/livekit.rs"));
    }

    /// `CatalogService`: the tools, backends, models and subagents this daemon can offer. Split out
    /// of [`connection`] by `#unbundle` node 8; served from `tddy-discovery`.
    #[allow(unused_imports, unused_variables)]
    pub mod catalog {
        include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
    }
    /// `ExecToolService`: executing a tool, and what has been executed. Served from
    /// `tddy-tool-engine`, which also defines and executes those tools — one catalog, one executor,
    /// one served coordinate.
    #[allow(unused_imports, unused_variables)]
    pub mod exec_tools {
        include!(concat!(env!("OUT_DIR"), "/exec_tools.rs"));
    }
    /// `WorkQueueService`: planning, querying and repointing a stack of dependent pull requests.
    /// Served from `tddy-workflow-recipes`, which already owns the recipes and the MCP tools.
    #[allow(unused_imports, unused_variables)]
    pub mod work_queue {
        include!(concat!(env!("OUT_DIR"), "/work_queue.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `catalog.proto`.
    pub mod tonic_catalog {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_catalog/catalog.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `exec_tools.proto`.
    pub mod tonic_exec_tools {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_exec_tools/exec_tools.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `work_queue.proto`.
    pub mod tonic_work_queue {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_work_queue/work_queue.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `session.proto`.
    pub mod tonic_session {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_session/session.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `project.proto`.
    pub mod tonic_project {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_project/project.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `demo_vm.proto`.
    pub mod tonic_demo_vm {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_demo_vm/demo_vm.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `local_token.proto`.
    pub mod tonic_local_token {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(
            env!("OUT_DIR"),
            "/tonic_local_token/local_token.rs"
        ));
    }

    /// `SessionService`: a session's whole life. Split out of [`connection`] by `#unbundle` node 9 —
    /// the family whose needs made `DaemonSessionHost` a god object.
    #[allow(unused_imports, unused_variables)]
    // Generated: `SessionListEvent`'s oneof carries a whole `SessionEntry` in its `upsert` arm, which
    // is what the wire sends; boxing it would only change the generated Rust, not the message.
    #[allow(clippy::large_enum_variant)]
    pub mod session {
        include!(concat!(env!("OUT_DIR"), "/session.rs"));
    }
    /// `ProjectService`: the repositories a daemon knows, their hosts and their branches.
    #[allow(unused_imports, unused_variables)]
    pub mod project {
        include!(concat!(env!("OUT_DIR"), "/project.rs"));
    }
    /// `DemoVmService`: the demo VM a session can be shown against. Served from `tddy-vm`.
    #[allow(unused_imports, unused_variables)]
    pub mod demo_vm {
        include!(concat!(env!("OUT_DIR"), "/demo_vm.rs"));
    }
    /// `LocalTokenService`: the one transport-restricted method in the surface — answered from
    /// `SO_PEERCRED` on the local socket and nowhere else.
    #[allow(unused_imports, unused_variables)]
    pub mod local_token {
        include!(concat!(env!("OUT_DIR"), "/local_token.rs"));
    }
    /// `RemoteGitService`: a daemon project served as a git remote. See
    /// `docs/ft/daemon/remote-git-repo.md`.
    #[allow(unused_imports, unused_variables)]
    pub mod remote_git {
        include!(concat!(env!("OUT_DIR"), "/remote_git.rs"));
    }
    /// `SessionAdmissionService` — the facilitating daemon admits an owning daemon to a session
    /// room with a scoped short-TTL token (PRD § "What attach does" step 3, the room-admission
    /// handshake). See `docs/ft/daemon/session-agent-roster.md`.
    #[allow(unused_imports, unused_variables)]
    pub mod session_admission {
        include!(concat!(env!("OUT_DIR"), "/session_admission.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod bsp {
        include!(concat!(env!("OUT_DIR"), "/bsp.rs"));
    }
    pub mod loopback_tunnel {
        include!(concat!(env!("OUT_DIR"), "/loopback_tunnel.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod vm {
        include!(concat!(env!("OUT_DIR"), "/vm.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod tasks {
        include!(concat!(env!("OUT_DIR"), "/tasks.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod actions {
        include!(concat!(env!("OUT_DIR"), "/actions.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod models {
        include!(concat!(env!("OUT_DIR"), "/models.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod vnc {
        include!(concat!(env!("OUT_DIR"), "/vnc.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod vnc_input {
        include!(concat!(env!("OUT_DIR"), "/vnc_input.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod screen_sharing {
        include!(concat!(env!("OUT_DIR"), "/screen_sharing.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod screen_sharing_input {
        include!(concat!(env!("OUT_DIR"), "/screen_sharing_input.rs"));
    }
    #[allow(unused_imports, unused_variables)]
    pub mod sandbox {
        include!(concat!(env!("OUT_DIR"), "/sandbox.rs"));
    }
    /// `DaemonConfigService` — the daemon's own settings, read and written by its UI. See
    /// `docs/ft/daemon/daemon-settings.md`.
    #[allow(unused_imports, unused_variables)]
    pub mod daemon_config {
        include!(concat!(env!("OUT_DIR"), "/daemon_config.rs"));
    }
    /// `AppDebugService` — the operator's dashboard windows attach here so sessions the operator
    /// switched on can reach them (`#app-debug`). See
    /// `docs/ft/coder/app-debug-tools.md`.
    #[allow(unused_imports, unused_variables)]
    pub mod app_debug {
        include!(concat!(env!("OUT_DIR"), "/app_debug.rs"));
    }
    /// `OperatorPromptService` — the operator's prompt store on the daemon that serves their UI
    /// (`#vault-prompt` 2/5). See `proto/operator_prompts.proto`.
    #[allow(unused_imports, unused_variables)]
    pub mod operator_prompts {
        include!(concat!(env!("OUT_DIR"), "/operator_prompts.rs"));
    }
    /// `SessionRoomService` — the LiveKit integration's "open this session's room or fail" call,
    /// registered only when that integration is wired. See `docs/ft/daemon/session-room.md`.
    #[allow(unused_imports, unused_variables)]
    pub mod session_room {
        include!(concat!(env!("OUT_DIR"), "/session_room.rs"));
    }
    pub mod reflection {
        include!(concat!(env!("OUT_DIR"), "/grpc.reflection.v1.rs"));
    }
    /// The `worktree.activity` broadcast payload. Messages only — the events are published on a
    /// data-channel topic, so there is no service type here to serve or call.
    #[allow(unused_imports, unused_variables)]
    pub mod worktree_activity {
        include!(concat!(env!("OUT_DIR"), "/worktree_activity.rs"));
    }
    /// `AcpService`: the protobuf mirror of ACP as an `RpcService` (stdio and LiveKit/`tddy_rpc`
    /// transports). Self-contained proto generated by the `tddy_codegen` RpcService pass.
    #[allow(dead_code, unused_imports, unused_variables)]
    pub mod acp {
        include!(concat!(env!("OUT_DIR"), "/tddy.acp.v1.rs"));
    }
    /// `TddyRemote` as an `RpcService` (stdio and LiveKit/`MultiRpcService` transports), reusing
    /// the tonic-generated message types from `crate::gen` via `extern_path`. Most of
    /// remote.proto's ~30 nested message types aren't referenced directly by the service methods
    /// (only transitively, through the already-extern'd `ClientMessage`/`ServerMessage`), so
    /// prost regenerates them here too as unused duplicates — harmless, but silenced like the
    /// other proto modules below.
    #[allow(dead_code, unused_imports, unused_variables)]
    pub mod remote {
        include!(concat!(env!("OUT_DIR"), "/rpc_remote/tddy.v1.rs"));
    }
}

/// Convert a [`serde_json::Value`] into the protobuf [`prost_types::Value`] wire form for a
/// `google.protobuf.Value` field.
///
/// [`serde_json::Value::Null`] at the top level maps to `None` — i.e. the proto field is left
/// unset. This gives the agent-activity "running row leaves `result` unset" / "empty input is
/// unset" semantics uniformly. Every other JSON shape maps faithfully: object →
/// `StructValue`, array → `ListValue`, string → `StringValue`, number → `NumberValue`, bool →
/// `BoolValue`. A `null` nested *inside* an object/array is preserved as a `NullValue` kind.
pub fn json_to_proto_value(value: &serde_json::Value) -> Option<prost_types::Value> {
    if value.is_null() {
        return None;
    }
    Some(json_to_prost_value(value))
}

fn json_to_prost_value(value: &serde_json::Value) -> prost_types::Value {
    use prost_types::value::Kind;
    let kind = match value {
        serde_json::Value::Null => Kind::NullValue(0),
        serde_json::Value::Bool(b) => Kind::BoolValue(*b),
        serde_json::Value::Number(n) => Kind::NumberValue(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Kind::StringValue(s.clone()),
        serde_json::Value::Array(arr) => Kind::ListValue(prost_types::ListValue {
            values: arr.iter().map(json_to_prost_value).collect(),
        }),
        serde_json::Value::Object(map) => Kind::StructValue(prost_types::Struct {
            fields: map
                .iter()
                .map(|(k, v)| (k.clone(), json_to_prost_value(v)))
                .collect(),
        }),
    };
    prost_types::Value { kind: Some(kind) }
}

/// Map a durable [`tddy_core::agent_activity::AgentActivityRecord`] onto its protobuf wire form
/// [`proto::activity::AgentActivityRecord`].
///
/// `activity.ActivityService` is the record's one coordinate since `#unbundle` node 7 moved
/// `StreamSessionActivity` there, so there is one such mapping again rather than two carrying
/// identical fields onto two generated types.
///
/// The structured `input` / `result` JSON values are carried as `google.protobuf.Value` via
/// [`json_to_proto_value`], so a top-level `Null` leaves the corresponding proto field unset.
/// All scalar fields are copied through verbatim.
pub fn agent_activity_to_proto(
    record: tddy_core::agent_activity::AgentActivityRecord,
) -> proto::activity::AgentActivityRecord {
    proto::activity::AgentActivityRecord {
        call_id: record.call_id,
        tool_name: record.tool_name,
        input: json_to_proto_value(&record.input),
        status: record.status,
        result: json_to_proto_value(&record.result),
        error_message: record.error_message,
        started_unix_ms: record.started_unix_ms,
        completed_unix_ms: record.completed_unix_ms,
        source: record.source,
        head_commit: record.head_commit,
        activity_seq: record.activity_seq,
        changed_paths: record.changed_paths,
    }
}

/// Combined `FileDescriptorSet` (serialized) for all service protos, used by the
/// gRPC `ServerReflection` service to serve descriptors at runtime.
pub static SERVICE_DESCRIPTOR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/service_descriptors.bin"));

/// Tonic-generated gRPC server/client for terminal.proto.
/// Uses the same message types as `proto::terminal` (via extern_path).
pub mod tonic_terminal {
    #![allow(unused_imports, clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tonic_terminal/terminal.rs"));
}

/// Tonic-generated gRPC server/client for sandbox.proto.
pub mod tonic_sandbox {
    #![allow(unused_imports, clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tonic_sandbox/sandbox.rs"));
}

/// Tonic-generated gRPC server/client for `host.proto`, sharing `proto::host`'s message types via
/// `extern_path`. Serves the Unix-domain-socket transport; every other transport goes through the
/// tddy-rpc `HostServiceServer` re-exported above.
pub mod tonic_host {
    #![allow(unused_imports, clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tonic_host/host.rs"));
}

/// Tonic-generated gRPC server/client for `worktree.proto`. See [`tonic_host`].
pub mod tonic_worktree {
    #![allow(unused_imports, clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tonic_worktree/worktree.rs"));
}

#[cfg(test)]
mod json_to_proto_value_tests {
    use super::json_to_proto_value;
    use prost_types::value::Kind;

    /// Unwrap the produced `Some(Value)` down to its `Kind`, failing loudly if the field was
    /// left unset — keeps each test asserting one exact kind.
    fn kind_of(value: &serde_json::Value) -> Kind {
        json_to_proto_value(value)
            .expect("expected the proto field to be set")
            .kind
            .expect("proto Value must carry a kind")
    }

    /// A top-level JSON `null` leaves the `google.protobuf.Value` field unset (`None`), giving
    /// agent-activity its "running row has no result / empty input is absent" semantics.
    #[test]
    fn maps_top_level_null_to_an_unset_field() {
        // Given
        let value = serde_json::Value::Null;

        // When
        let proto = json_to_proto_value(&value);

        // Then
        assert_eq!(
            proto, None,
            "top-level null must leave the proto field unset"
        );
    }

    /// A bare JSON string maps to a `StringValue`, so non-object tool text round-trips faithfully.
    #[test]
    fn maps_a_bare_string_to_a_string_value() {
        // Given
        let value = serde_json::json!("hello");

        // When
        let kind = kind_of(&value);

        // Then
        assert_eq!(kind, Kind::StringValue("hello".to_string()));
    }

    /// A JSON object maps to a `StructValue` whose fields carry the object's entries.
    #[test]
    fn maps_an_object_to_a_struct_value() {
        // Given
        let value = serde_json::json!({ "command": "x" });

        // When
        let kind = kind_of(&value);

        // Then
        let Kind::StructValue(s) = kind else {
            panic!("expected a StructValue, got {kind:?}");
        };
        assert_eq!(s.fields.len(), 1, "struct must carry exactly one field");
        assert_eq!(
            s.fields.get("command").and_then(|v| v.kind.clone()),
            Some(Kind::StringValue("x".to_string())),
            "the 'command' field must be a StringValue('x')"
        );
    }

    /// A JSON array maps to a `ListValue` preserving element order and kinds.
    #[test]
    fn maps_an_array_to_a_list_value() {
        // Given
        let value = serde_json::json!(["a", "b"]);

        // When
        let kind = kind_of(&value);

        // Then
        let Kind::ListValue(list) = kind else {
            panic!("expected a ListValue, got {kind:?}");
        };
        let kinds: Vec<Option<Kind>> = list.values.into_iter().map(|v| v.kind).collect();
        assert_eq!(
            kinds,
            vec![
                Some(Kind::StringValue("a".to_string())),
                Some(Kind::StringValue("b".to_string())),
            ]
        );
    }

    /// A JSON boolean maps to a `BoolValue`.
    #[test]
    fn maps_a_bool_to_a_bool_value() {
        // Given
        let value = serde_json::json!(true);

        // When
        let kind = kind_of(&value);

        // Then
        assert_eq!(kind, Kind::BoolValue(true));
    }

    /// A JSON number maps to a `NumberValue` (IEEE-754 double).
    #[test]
    fn maps_a_number_to_a_number_value() {
        // Given
        let value = serde_json::json!(42);

        // When
        let kind = kind_of(&value);

        // Then
        assert_eq!(kind, Kind::NumberValue(42.0));
    }

    /// A `null` nested inside an object is preserved as a `NullValue` kind — only a *top-level*
    /// null unsets the field. This guards the doc-comment claim on [`json_to_proto_value`].
    #[test]
    fn preserves_a_null_nested_inside_an_object_as_null_value() {
        // Given
        let value = serde_json::json!({ "a": null });

        // When
        let kind = kind_of(&value);

        // Then
        let Kind::StructValue(s) = kind else {
            panic!("expected a StructValue, got {kind:?}");
        };
        assert_eq!(
            s.fields.get("a").and_then(|v| v.kind.clone()),
            Some(Kind::NullValue(0)),
            "a nested null must be preserved as a NullValue kind, not dropped"
        );
    }
}

#[cfg(test)]
mod integration_tests;

#[cfg(test)]
mod test_util {
    /// Spawn a gRPC server on an ephemeral port. Returns the endpoint URL
    /// and the server's JoinHandle. Yields once to let the server start.
    pub async fn spawn_server(
        router: tonic::transport::server::Router,
    ) -> (
        String,
        tokio::task::JoinHandle<Result<(), tonic::transport::Error>>,
    ) {
        let listener = tokio::net::TcpListener::bind("[::1]:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let endpoint = format!("http://[::1]:{}", port);

        let handle = tokio::spawn(async move {
            router
                .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                .await
        });

        tokio::task::yield_now().await;
        (endpoint, handle)
    }

    /// Spawn a gRPC server on an ephemeral port and return a connected client.
    pub async fn spawn_server_and_connect(
        router: tonic::transport::server::Router,
    ) -> crate::gen::tddy_remote_client::TddyRemoteClient<tonic::transport::Channel> {
        let (endpoint, _handle) = spawn_server(router).await;
        crate::gen::tddy_remote_client::TddyRemoteClient::connect(endpoint)
            .await
            .unwrap()
    }
}
