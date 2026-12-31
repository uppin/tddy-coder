//! The interface of `tddy-model-registry`: what a caller reads of the registry without holding
//! its store.
//!
//! The [`crate::api`] module holds one port, `RegistryAssistants`. The store, the RPC services, the
//! provider clients and the provider agent are the implementation's.
//!
//! This file is the crate root of the `tddy_model_registry_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
