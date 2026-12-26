//! A VM backend whose qemu "processes" live in a shared set the process probe reads, and a library
//! holding one VM, `build-box`.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_vm::vm::{ForwardHandle, PortForward, RunningVm, VerifyResult, Vm, VmConfig, VmError};
use tddy_vm::vm_manifest::{LoginPolicy, RunPolicy, VmManifest};
use tddy_vm::{ProcessProbe, VmAccel, VmArch, VmLibrary, VmManager};
use tempfile::TempDir;

pub const VM: &str = "build-box";
pub const PID: u32 = 4242;

/// The qemu processes alive right now.
#[derive(Clone, Default)]
pub struct TheProcesses(pub Arc<Mutex<BTreeSet<u32>>>);

impl ProcessProbe for TheProcesses {
    fn is_alive(&self, pid: u32) -> bool {
        self.0.lock().unwrap().contains(&pid)
    }
}

/// Boots by starting process [`PID`] (or failing with `boot_error`); shutting down ends it.
pub struct AQemu {
    pub processes: TheProcesses,
    pub boot_error: Option<String>,
}

#[async_trait]
impl Vm for AQemu {
    async fn boot(&self, config: &VmConfig) -> Result<RunningVm, VmError> {
        if let Some(why) = &self.boot_error {
            return Err(VmError::BootFailed(why.clone()));
        }
        self.processes.0.lock().unwrap().insert(PID);
        Ok(RunningVm {
            ssh_host_port: config.ssh_host_port,
            monitor_socket: "/tmp/tddy-test-monitor.sock".to_string(),
            pid: PID,
            login: config.login.clone(),
        })
    }

    async fn deploy(&self, _vm: &RunningVm, _steps: &[String]) -> Result<(), VmError> {
        unreachable!("a lifecycle never deploys")
    }

    async fn verify(&self, _vm: &RunningVm, _command: &str) -> Result<VerifyResult, VmError> {
        unreachable!("a lifecycle never verifies")
    }

    async fn forward(
        &self,
        _vm: &RunningVm,
        _port_forward: &PortForward,
    ) -> Result<ForwardHandle, VmError> {
        unreachable!("a lifecycle never forwards")
    }

    async fn shutdown(&self, vm: RunningVm) -> Result<(), VmError> {
        self.processes.0.lock().unwrap().remove(&vm.pid);
        Ok(())
    }
}

pub fn a_vm_manifest(name: &str) -> VmManifest {
    VmManifest {
        name: name.to_string(),
        prepared_base: None,
        image_path: Some("/images/build-box.qcow2".to_string()),
        run: RunPolicy {
            memory: "2048M".to_string(),
            cpus: 2,
            disk_size: "20G".to_string(),
            ssh_host_port: 2222,
            port_forwards: vec![],
            arch: VmArch::X86_64,
            accel: VmAccel::Tcg,
        },
        login: LoginPolicy {
            username: "tddy".to_string(),
            ssh_private_key: None,
            ssh_public_key: None,
        },
    }
}

/// A library at `dir` holding [`VM`].
pub fn a_library_in(dir: &TempDir) -> VmLibrary {
    let library = VmLibrary::with_fs(dir.path(), tddy_fs_testing::disk_fs());
    library.init().unwrap();
    library.write_manifest(&a_vm_manifest(VM)).unwrap();
    library
}

pub fn a_manager(
    dir: &TempDir,
    processes: &TheProcesses,
    boot_error: Option<&str>,
) -> Arc<VmManager> {
    Arc::new(VmManager::from_library(
        a_library_in(dir),
        Box::new(AQemu {
            processes: processes.clone(),
            boot_error: boot_error.map(String::from),
        }),
    ))
}
