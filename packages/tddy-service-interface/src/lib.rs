//! tddy-service-interface: the generated protocol of `tddy-service`, a crate of its own.
//!
//! **Class: `interface`** (`tools/flat-dependencies/crates.json`). An interface holds values,
//! traits and schemas only: this crate carries the generated protobuf / connect-rpc / tonic code
//! of every service, the combined descriptor, the wire constants two ends of a broadcast must
//! agree on, and the pure conversion helpers that map plain data onto generated messages. It
//! depends on libraries, contracts and other interfaces only — never on an implementation — so any
//! crate that needs nothing but the protocol depends on this one instead of `tddy-service`.
//!
//! `tddy-service` (the deep module) depends on this crate and re-exports it, so every
//! `tddy_service::proto::…` path keeps resolving: the implementations, the transcript I/O and the
//! conversions that need `tddy-core` stayed there.
//!
//! The build script (`build.rs`, moved here with `build/`) compiles the `.proto` files of this
//! crate with tonic-build and prost-build through `tddy-codegen`, exactly as `tddy-service`'s did;
//! the root module layout (`gen`, `proto`, `tonic_*`) is kept so the generated `crate::…` paths
//! and the build scripts of `tddy-index-daemon` and `tddy-terminal-rpc` hold.

// The tonic adapters `tddy-codegen` emits convert a refusal through `to_tonic_status` /
// `to_rpc_status` reached as `tddy_service_interface::…` (the codegen's `TONIC_STATUS_PATH`).
// Adapters generated *into this crate* therefore need the crate to be nameable from inside itself.
extern crate self as tddy_service_interface;

pub mod agent_activity;
mod auth_redacted_debug;
pub mod codex_oauth_scan;
pub mod codex_oauth_validate;
pub mod convert;
mod operator_prompts_redacted_debug;
pub mod participant_identity;
pub mod service_coordinates;
pub mod session_activity;
pub mod session_agents;
pub mod token_minting;
pub mod tonic_status;
pub mod worktree_activity;

pub use codex_oauth_scan::{
    CodexOAuthDetected, CodexOAuthPending, CodexOAuthSession, CodexOAuthSessionState,
};
pub use participant_identity::{
    may_be_daemon_discovery_identity, RESERVED_DAEMON_IDENTITY_PREFIX,
    SCREEN_SHARE_HOST_IDENTITY_PREFIX, SPLIT_AGENT_IDENTITY_PREFIX,
};
pub use proto::acp::{AcpService, AcpServiceServer};
pub use proto::bsp::BspServiceServer;
pub use proto::demo_vm::DemoVmServiceServer;
pub use proto::models::{ModelRegistryService, ModelRegistryServiceServer};
pub use proto::remote_git::RemoteGitServiceServer;
pub use proto::screen_sharing::ScreenSharingServiceServer;
pub use proto::session_files::SessionFilesServiceServer;
pub use proto::terminal::TerminalServiceServer;
pub use service_coordinates::SESSION_FILES_SERVICE;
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
    /// transports), generated by the `tddy_codegen` RpcService pass. The service only: its messages
    /// are `tddy_service_acp::proto`'s.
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
