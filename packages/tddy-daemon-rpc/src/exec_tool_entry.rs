//! Registers an [`exec_tools.ExecToolService`] implementation on the `tddy-rpc` transport.

use std::sync::Arc;

use tddy_rpc::RpcService;
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecToolServiceServer};

use tddy_tool_engine_api::api::exec_tool::EXEC_TOOL_SERVICE;

/// The `exec_tools.ExecToolService` entry a host's wiring layer registers.
#[must_use]
pub fn build_exec_tool_entry<S>(service: S) -> tddy_rpc::ServiceEntry
where
    S: ExecToolService + Send + Sync + 'static,
{
    tddy_rpc::ServiceEntry {
        name: EXEC_TOOL_SERVICE,
        service: Arc::new(ExecToolServiceServer::new(service)) as Arc<dyn RpcService>,
    }
}
