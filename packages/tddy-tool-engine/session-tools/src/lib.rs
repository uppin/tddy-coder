//! The tool families of a session that are only names, definitions, arguments, offering rules and a
//! call to a port trait.
//!
//! A library part of `tddy-tool-engine`: it does no I/O of its own and holds no state. The engine and
//! the daemon hand it the filesystem port and implement its ports.

pub mod target_host;
pub mod tool_def;
pub mod work_item_annotation_tools;
pub mod work_item_commit_flow_tools;
