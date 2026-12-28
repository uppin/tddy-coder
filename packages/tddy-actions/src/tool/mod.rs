//! The registry and host-side resolution of declared tools: the set a host knows, the daemon
//! process as a [`ToolHost`], and the resolution of a definition against a host into a
//! [`ResolvedTool`].
//!
//! The vocabulary being resolved — [`ToolDef`], the sections, the errors and the argv rendering —
//! is the interface's (`tddy_actions_api::api::tool`); the implementation depends on it and
//! re-exports it, so a caller of this crate keeps one path. The built-in tool YAML is embedded
//! here (`tddy_rust_api` has no `compile_data`).

mod registry;
mod resolve;

pub use registry::{ToolRegistry, BUILTIN_SUPPORT_TOOLS, BUILTIN_TOOLS};
pub use resolve::{resolve_sibling, ProcessToolHost};

// The tool vocabulary is the interface's; the implementation re-exports it.
pub use tddy_actions_api::api::tool::{
    render_argv, ArgvItem, Egress, ExtensionOwner, FileItem, HomeSection, HostPattern,
    HostPatternError, NetworkSection, PolicySection, ResolvedTool, RouteGuard, RunSection,
    SecretItem, SecretItemSource, TargetBinary, TemplateParams, ToolBinary, ToolDef, ToolError,
    ToolHost, Transport, DEFAULT_EGRESS_PORT, TOOL_SCHEMA_VERSION,
};
