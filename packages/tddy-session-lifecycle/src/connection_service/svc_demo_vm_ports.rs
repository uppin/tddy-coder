//! Family O — `demo_vm.DemoVmService`.

use std::sync::Arc;

use tddy_service::DemoVmServiceServer;

use super::DaemonSessionHost;
use crate::connection_service::demo_vm_service::DemoVmServiceImpl;

impl DaemonSessionHost {
    /// Install what runs a session's demo VM (builder). Without it a demo VM start is refused.
    #[must_use]
    pub fn with_demo_vm(mut self, vm: Arc<dyn tddy_vm_api::api::Vm>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_demo_vm");
        self.ports.demo_vm = Some(vm);
        self
    }

    #[must_use]
    pub fn demo_vm_entry(self: &Arc<Self>) -> tddy_rpc::ServiceEntry {
        tddy_rpc::ServiceEntry {
            name: "demo_vm.DemoVmService",
            service: Arc::new(DemoVmServiceServer::new(DemoVmServiceImpl::new(
                self.demo_vm_service_state(),
            ))) as Arc<dyn tddy_rpc::RpcService>,
        }
    }
}
