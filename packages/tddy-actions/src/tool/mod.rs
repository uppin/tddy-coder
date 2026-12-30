//! The daemon process as a tool host: the adapter that answers a tool's binary resolution from the
//! process's own environment and `PATH`.
//!
//! The declared-tool vocabulary and the registry that resolves it are the library
//! `tddy-actions-tools`; the port this adapter implements is `tddy-actions-contract`'s `ToolHost`.

mod process_host;

pub use process_host::ProcessToolHost;
