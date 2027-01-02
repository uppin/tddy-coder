//! [`ServiceSurfaces`]: which services answer on each of the coder's transports. Composition only.

use std::sync::Arc;

use tddy_coder::rpc_surfaces::{GrpcSurface, PresenterViews, RoomSurface, RpcSurfaces, WebSignIn};
use tddy_coder::session_participant::terminal_session_service::SessionTerminals;
use tddy_rpc::{MultiRpcService, RpcService, ServiceEntry};

/// The surfaces of `tddy-service`, with terminals rendered over `fs`.
pub struct ServiceSurfaces {
    fs: Arc<dyn tddy_fs::Fs>,
}

impl ServiceSurfaces {
    pub fn new(fs: Arc<dyn tddy_fs::Fs>) -> Self {
        Self { fs }
    }

    fn virtual_tuis(
        &self,
        views: PresenterViews,
        mouse: bool,
    ) -> Arc<tddy_tui::PresenterVirtualTuis> {
        Arc::new(tddy_tui::PresenterVirtualTuis::new(
            self.fs.clone(),
            views,
            mouse,
        ))
    }
}

impl RpcSurfaces for ServiceSurfaces {
    fn grpc(&self, surface: GrpcSurface) -> tonic::service::Routes {
        let GrpcSurface {
            views,
            mouse,
            channels,
        } = surface;
        let mut routes = tonic::service::Routes::default().add_service(
            tddy_service::gen::tddy_remote_server::TddyRemoteServer::new(
                tddy_service::TddyRemoteService::with_view_factory(views.clone()),
            ),
        );
        if let Some(channels) = channels {
            routes = routes
                .add_service(
                    tddy_service::gen::presenter_observer_server::PresenterObserverServer::new(
                        tddy_service::PresenterObserverService::new(channels.events),
                    ),
                )
                .add_service(
                    tddy_service::gen::presenter_intent_server::PresenterIntentServer::new(
                        tddy_service::PresenterIntentService::new(channels.intents),
                    ),
                );
        }
        routes.add_service(
            tddy_service::tonic_terminal::terminal_service_server::TerminalServiceServer::new(
                tddy_service::TerminalServiceVirtualTui::new(self.virtual_tuis(views, mouse)),
            ),
        )
    }

    fn stdio(&self, views: PresenterViews) -> Arc<dyn RpcService> {
        Arc::new(tddy_service::proto::remote::TddyRemoteServer::new(
            tddy_service::TddyRemoteService::with_view_factory(views),
        ))
    }

    fn web(
        &self,
        sign_in: Option<WebSignIn<'_>>,
        token_service: Option<ServiceEntry>,
    ) -> MultiRpcService {
        let mut entries = vec![ServiceEntry {
            name: "test.EchoService",
            service: Arc::new(tddy_service::EchoServiceServer::new(
                tddy_service::EchoServiceImpl,
            )) as Arc<dyn RpcService>,
        }];
        entries.extend(token_service);
        entries.extend(sign_in.map(auth_service_entry));
        with_reflection(entries)
    }

    fn room(&self, surface: RoomSurface) -> MultiRpcService {
        let RoomSurface {
            views,
            mouse,
            on_terminal_output,
            token_service,
            session,
        } = surface;
        let terminal = tddy_service::TerminalServiceVirtualTui::with_output_hook(
            self.virtual_tuis(views.clone(), mouse),
            on_terminal_output,
        );
        let mut entries = vec![ServiceEntry {
            name: "terminal.TerminalService",
            service: Arc::new(tddy_service::TerminalServiceServer::new(terminal))
                as Arc<dyn RpcService>,
        }];
        entries.extend(token_service);
        entries.push(ServiceEntry {
            name: tddy_service::LoopbackTunnelServiceServer::<
                tddy_service::LoopbackTunnelServiceImpl,
            >::NAME,
            service: Arc::new(tddy_service::LoopbackTunnelServiceServer::new(
                tddy_service::LoopbackTunnelServiceImpl,
            )) as Arc<dyn RpcService>,
        });
        entries.extend(session);
        // The Presenter view-adapters and the reflection, so this surface cannot diverge from the
        // other transports on which of them a browser View can reach.
        tddy_service::session_view_adapter_surface(entries, views)
    }

    fn session(&self, entries: Vec<ServiceEntry>) -> MultiRpcService {
        with_reflection(entries)
    }

    fn terminals(&self, session: SessionTerminals) -> ServiceEntry {
        crate::session_terminals::terminal_entry(session)
    }
}

/// `entries`, and a reflection entry that lists them.
fn with_reflection(mut entries: Vec<ServiceEntry>) -> MultiRpcService {
    let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
    entries.push(tddy_service::reflection_entry_from(&names));
    MultiRpcService::new(entries)
}

/// The `auth.AuthService` of `sign_in`: built without a session-token signer.
fn auth_service_entry(sign_in: WebSignIn<'_>) -> ServiceEntry {
    match sign_in {
        WebSignIn::Stub {
            client_id,
            codes,
            callback_url,
        } => {
            let stub = match callback_url {
                Some(callback_url) => {
                    tddy_github::StubGitHubProvider::new_with_callback(&callback_url, client_id)
                }
                None => tddy_github::StubGitHubProvider::new("https://github.com", client_id),
            };
            if let Some(codes) = codes {
                stub.register_code_mappings(codes);
            }
            served_auth_service(stub)
        }
        WebSignIn::Confidential {
            client_id,
            secret,
            redirect_uri,
        } => served_auth_service(tddy_github::RealGitHubProvider::new(
            client_id,
            secret,
            &redirect_uri,
        )),
    }
}

/// `provider` served as `auth.AuthService`.
fn served_auth_service<P: tddy_github::GitHubOAuthProvider>(provider: P) -> ServiceEntry {
    let auth_server =
        tddy_service::AuthServiceServer::new(tddy_github::AuthServiceImpl::new(provider));
    ServiceEntry {
        name: "auth.AuthService",
        service: Arc::new(auth_server) as Arc<dyn RpcService>,
    }
}
