//! Registers a [`catalog.CatalogService`] implementation on the `tddy-rpc` transport.
//!
//! The handler behind it is this crate's [`CatalogRpcHandler`](crate::CatalogRpcHandler); this
//! module publishes the coordinate the stack moved family A to.

use std::sync::Arc;

use tddy_rpc::RpcService;
use tddy_service_interface::proto::catalog::{CatalogService, CatalogServiceServer};

/// The coordinate `catalog.proto`'s four methods are served at.
pub const CATALOG_SERVICE: &str = "catalog.CatalogService";

/// The `catalog.CatalogService` entry a host's wiring layer registers.
#[must_use]
pub fn build_catalog_entry<S>(service: S) -> tddy_rpc::ServiceEntry
where
    S: CatalogService + Send + Sync + 'static,
{
    tddy_rpc::ServiceEntry {
        name: CATALOG_SERVICE,
        service: Arc::new(CatalogServiceServer::new(service)) as Arc<dyn RpcService>,
    }
}

#[cfg(test)]
mod unbundle_catalog_entry_tests {
    #[test]
    fn names_the_service_family_a_moves_to() {
        struct EmptyCatalog;
        #[async_trait::async_trait]
        impl tddy_service_interface::proto::catalog::CatalogService for EmptyCatalog {
            async fn list_tools(
                &self,
                _request: tddy_rpc::Request<
                    tddy_service_interface::proto::catalog::ListToolsRequest,
                >,
            ) -> Result<
                tddy_rpc::Response<tddy_service_interface::proto::catalog::ListToolsResponse>,
                tddy_rpc::Status,
            > {
                Ok(tddy_rpc::Response::new(
                    tddy_service_interface::proto::catalog::ListToolsResponse { tools: vec![] },
                ))
            }
            async fn list_agents(
                &self,
                _request: tddy_rpc::Request<
                    tddy_service_interface::proto::catalog::ListAgentsRequest,
                >,
            ) -> Result<
                tddy_rpc::Response<tddy_service_interface::proto::catalog::ListAgentsResponse>,
                tddy_rpc::Status,
            > {
                Ok(tddy_rpc::Response::new(
                    tddy_service_interface::proto::catalog::ListAgentsResponse {
                        agents: vec![],
                        session_types: vec![],
                    },
                ))
            }
            async fn list_agent_models(
                &self,
                _request: tddy_rpc::Request<
                    tddy_service_interface::proto::catalog::ListAgentModelsRequest,
                >,
            ) -> Result<
                tddy_rpc::Response<tddy_service_interface::proto::catalog::ListAgentModelsResponse>,
                tddy_rpc::Status,
            > {
                Ok(tddy_rpc::Response::new(
                    tddy_service_interface::proto::catalog::ListAgentModelsResponse {
                        models: vec![],
                        default_model: String::new(),
                    },
                ))
            }
            async fn list_subagents(
                &self,
                _request: tddy_rpc::Request<
                    tddy_service_interface::proto::catalog::ListSubagentsRequest,
                >,
            ) -> Result<
                tddy_rpc::Response<tddy_service_interface::proto::catalog::ListSubagentsResponse>,
                tddy_rpc::Status,
            > {
                Ok(tddy_rpc::Response::new(
                    tddy_service_interface::proto::catalog::ListSubagentsResponse {
                        subagents: vec![],
                    },
                ))
            }
        }
        assert_eq!(
            super::build_catalog_entry(EmptyCatalog).name,
            "catalog.CatalogService"
        );
    }
}
