//! tddy-service: Service definitions and implementations for tddy-coder.
//!
//! Exposes TddyRemote service for programmatic control via bidirectional streaming:
//! clients send UserIntent, receive PresenterView events.
//! Also provides EchoServiceImpl and TerminalServiceVirtualTui for LiveKit/gRPC terminal streaming.
//!
//! The generated protocol of these services — the protobuf / connect-rpc / tonic types compiled
//! from the `.proto` files, the descriptor and the wire constants — is
//! [`tddy-service-interface`](../tddy-service-interface), a crate of its own (class `interface`).
//! The ACP messages are `tddy-service-acp`'s, and the replay of a session's transcript is the
//! library `tddy-service-replay`.
//! This crate depends on it and re-exports it, so every `tddy_service::proto::…` path keeps
//! resolving: callers that need nothing but the protocol depend on the interface crate instead.

pub mod convert;
pub mod convert_acp;
pub mod echo_service;
pub mod loopback_tunnel_service;
pub mod observer_service;
pub mod presenter_intent_service;
pub mod reflection_service;
pub mod service;
pub mod service_acp;
pub mod terminal_service;
pub mod token_service;

// The generated protocol lives in `tddy-service-interface`; these re-exports keep every
// `tddy_service::…` path that used to resolve here resolving still — the implementations below
// reach the generated types through them as well.
pub use tddy_service_interface::codex_oauth_scan;
pub use tddy_service_interface::codex_oauth_validate;
pub use tddy_service_interface::gen;
pub use tddy_service_interface::participant_identity;
pub use tddy_service_interface::proto;
pub use tddy_service_interface::service_coordinates;
pub use tddy_service_interface::session_activity;
pub use tddy_service_interface::session_agents;
pub use tddy_service_interface::tonic_host;
pub use tddy_service_interface::tonic_sandbox;
pub use tddy_service_interface::tonic_status;
pub use tddy_service_interface::tonic_terminal;
pub use tddy_service_interface::tonic_worktree;
pub use tddy_service_interface::worktree_activity;
pub use tddy_service_interface::SERVICE_DESCRIPTOR_BYTES;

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
