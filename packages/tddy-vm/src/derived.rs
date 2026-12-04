//! The library's VMs as derived hosts (kind `vm`), usable while running — so a VM can be added to a
//! hosts roster and resolved by the lifecycle.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_service::derived_hosts::DerivedHostSource;
use tddy_service::proto::host::{DerivedHost, DerivedHostKind};

use crate::registry::VmManager;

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

    async fn list(&self, os_user: &str) -> Result<Vec<DerivedHost>, String> {
        let _ = (os_user, &self.parent_instance_id, &self.manager);
        todo!("TODO(vm-lifecycle): implement")
    }
}
