//! The demo VM service of this daemon (family O), built from the session host it is then given to.

use std::collections::HashMap;
use std::sync::Arc;

use tddy_demo_vm_service::activity_hub::DemoVmState;
use tddy_demo_vm_service::demo_vm_service::DemoVmServiceImpl;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

/// One service, and so one table of VMs, over `host`'s data root, caller resolver, idle tracker and
/// config. Call it after `host` has its idle tracker: the service keeps the one it is built with.
pub(super) fn demo_vm_service(host: &DaemonSessionHost) -> Arc<DemoVmServiceImpl> {
    Arc::new(DemoVmServiceImpl::new(DemoVmState {
        demo_vm_state: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        tddy_data_dir: host.tddy_data_dir().to_path_buf(),
        user_resolver: host.user_resolver(),
        rpc_activity: host.rpc_activity(),
        config: host.config().clone(),
        demo_plans: Some(Arc::new(
            tddy_workflow_recipes::session_demo_plans::SessionDemoPlans {
                fs: Arc::new(tddy_fs::DiskFs),
            },
        )),
        vm: Some(Arc::new(tddy_vm::QemuVm)),
    }))
}
