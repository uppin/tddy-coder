//! The interface of `tddy-vm`: the [`api::Vm`] port and its values, for a caller that drives a VM
//! without choosing what runs it. QEMU, the image builds and the VM library stay in `tddy-vm`,
//! which re-exports this interface at every old path.
//!
//! This file is the crate root of the `tddy_vm_api` crate.

#[path = "mod.rs"]
pub mod api;
