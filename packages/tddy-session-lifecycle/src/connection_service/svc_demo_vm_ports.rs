//! Family O — `demo_vm.DemoVmService`.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::demo_vm::{
    DemoVmService, GetDemoVmStatusRequest, GetDemoVmStatusResponse, StartDemoVmRequest,
    StartDemoVmResponse, StopDemoVmRequest, StopDemoVmResponse,
};
use tddy_service_interface::DemoVmServiceServer;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install the `demo_vm.DemoVmService` this host serves (builder). Without one every call of
    /// that service is refused.
    #[must_use]
    pub fn with_demo_vm(mut self, service: Arc<dyn tddy_rpc::RpcService>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_demo_vm");
        self.ports.demo_vm = service;
        self
    }

    #[must_use]
    pub fn demo_vm_entry(self: &Arc<Self>) -> tddy_rpc::ServiceEntry {
        tddy_rpc::ServiceEntry {
            name: "demo_vm.DemoVmService",
            service: Arc::clone(&self.ports.demo_vm),
        }
    }
}

/// The service of a host that was given none: still listed at its coordinate, and every call of it
/// refused.
pub(super) fn no_demo_vm_service() -> Arc<dyn tddy_rpc::RpcService> {
    Arc::new(DemoVmServiceServer::new(NoDemoVm))
}

struct NoDemoVm;

fn no_demo_vm() -> Status {
    Status::failed_precondition("no demo VM service is installed on this host")
}

#[async_trait]
impl DemoVmService for NoDemoVm {
    async fn start_demo_vm(
        &self,
        _request: Request<StartDemoVmRequest>,
    ) -> Result<Response<StartDemoVmResponse>, Status> {
        Err(no_demo_vm())
    }

    async fn stop_demo_vm(
        &self,
        _request: Request<StopDemoVmRequest>,
    ) -> Result<Response<StopDemoVmResponse>, Status> {
        Err(no_demo_vm())
    }

    async fn get_demo_vm_status(
        &self,
        _request: Request<GetDemoVmStatusRequest>,
    ) -> Result<Response<GetDemoVmStatusResponse>, Status> {
        Err(no_demo_vm())
    }
}
