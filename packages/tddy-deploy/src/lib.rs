//! Deployment profiles owned by a daemon (`#remote-deploy`).
//!
//! The interface — the profile values and the [`api::ProfileStore`] port — is the
//! `tddy_deploy_api` crate, built from the `api/` directory beside this file; this crate depends on
//! it and re-exports it. What is here stores them: [`profile_store::FileProfileStore`], one YAML
//! file per profile under the daemon's data dir, validated on write.

pub use tddy_deploy_api::api;

pub mod profile_store;
