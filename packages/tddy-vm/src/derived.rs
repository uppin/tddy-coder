//! The library's VMs as derived hosts (kind `vm`), usable while running — so a VM can be added to a
//! hosts roster and resolved by the lifecycle.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_service_api::api::derived_hosts::DerivedHostSource;
use tddy_service_interface::proto::host::{DerivedHost, DerivedHostKind};

use crate::host_lifecycle::vm_host_id;
use crate::registry::{VmManager, VmState};

/// [`DerivedHostSource`] over this daemon's VM library.
pub struct VmDerivedHosts {
    parent_instance_id: String,
    manager: Arc<VmManager>,
}

impl VmDerivedHosts {
    pub fn new(parent_instance_id: impl Into<String>, manager: Arc<VmManager>) -> Self {
        Self {
            parent_instance_id: parent_instance_id.into(),
            manager,
        }
    }
}

#[async_trait]
impl DerivedHostSource for VmDerivedHosts {
    fn kind(&self) -> DerivedHostKind {
        DerivedHostKind::Vm
    }

    async fn list(&self, _os_user: &str) -> Result<Vec<DerivedHost>, String> {
        Ok(self
            .manager
            .list()
            .await
            .into_iter()
            .map(|(spec, state)| {
                let usable = state == VmState::Running;
                let unusable_reason = if usable {
                    String::new()
                } else {
                    match state {
                        VmState::Booting => "the VM is starting".to_string(),
                        VmState::Error(e) => format!("the VM failed: {e}"),
                        _ => "the VM is stopped".to_string(),
                    }
                };
                DerivedHost {
                    id: vm_host_id(&self.parent_instance_id, &spec.name),
                    label: spec.name.clone(),
                    kind: DerivedHostKind::Vm as i32,
                    parent_instance_id: self.parent_instance_id.clone(),
                    target: None,
                    usable,
                    unusable_reason,
                }
            })
            .collect())
    }
}
