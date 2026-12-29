//! Cross-platform sandbox abstraction for running confined processes.
//!
//! Platform-specific spawn is provided by `tddy-sandbox-darwin` on macOS.
//! Product-specific read/copy/policy recipes live in `tddy-sandbox-recipes`.
//!
//! The plan and spec values, the egress policy, the error, the log names and the host-effect
//! ports are the interface (`tddy-sandbox/api`, the `tddy_sandbox_api` crate beside this file);
//! the pure rules and the child-process handle are the library `tddy-sandbox-rules`. Both are
//! re-exported here, so every `tddy_sandbox::…` path a caller had keeps working. The host
//! effects themselves — materialising, exec-read probing, the context tree and dir — are
//! [`SandboxEffects`], the one implementation of the ports, injected by a wiring crate.

// The interface: the `tddy_sandbox_api` crate, built from the `api/` directory beside this
// file; the implementation depends on it and re-exports it.
pub use tddy_sandbox_api::api;

mod context_dir;
mod context_manifest;
mod exec_reads;
mod materialize;
pub mod ports_impl;
mod spec;

// The interface's values and pure rules, at the crate root where callers always found them.
pub use crate::context_dir::{
    clear_context_stale_on, copy_context_from_repo_on, copy_tree_on, copy_tree_within_root_on,
    mark_context_stale_on, SandboxContextDir,
};
pub use crate::context_manifest::context_manifest_of_worktree_on;
pub use crate::context_manifest::links::{create_context_link_on, prepare_context_write_on};
pub use crate::context_manifest::walk::context_reach_on;
pub use crate::exec_reads::{
    binary_exec_reads, detect_toolchain_reads, path_traversal_reads_on, process_exec_reads,
};
pub use crate::materialize::{
    materialize_copies_on, materialize_secrets_on, materialize_symlinks_on,
};
pub use crate::ports_impl::SandboxEffects;

// The `:api`'s host-effect ports, at the root where this crate's own code and tests name them.
pub use api::{
    allow_listed_link, builder, could_contain_matches, diff_manifests, egress_log_path,
    followed_preamble_target, is_excluded, is_preamble_path, is_reached_through_link,
    is_withheld_from_links, is_withheld_through_a_link, managed_codebase_preamble,
    matches_any_exclusion, matches_context_globs, names_a_link, network, normalize_context_path,
    normalized_context_path, prepend_preamble, relative_link_target, session_id_from, sha256_hex,
    system_baseline_reads, with_compiled_pattern, with_stale_marker, without_stale_marker,
    CgroupConfig, ContextEntry, ContextLink, ContextManifest, ContextReach, CopySpec, EgressPolicy,
    EgressPolicyArgError, EnvSpec, HostPattern, MachPolicy, ManifestDiff, MountSpec, NetworkSpec,
    PolicySpec, ReadKind, ReadReason, ReadSpec, ResourceLimits, SandboxBuilder, SandboxError,
    SandboxHandle, SandboxPlan, SandboxSpec, SecretSource, SecretSpec, SubagentReplacement,
    SymlinkSpec, ALLOW_MATCH_OPTIONS, CONTEXT_EXCLUDE_GLOBS, CONTEXT_SECRET_GLOBS,
    MANAGED_CODEBASE_PREAMBLE, SANDBOX_EXEC_STDERR_LOG, SANDBOX_EXEC_STDOUT_LOG,
    SANDBOX_RUNNER_FAILURE, SANDBOX_RUNNER_LOG, SANDBOX_SPAWN_MANIFEST,
};
pub use tddy_sandbox_contract::ports::{
    ContextAllowList, ContextDirBuilder, ContextTree, ExecReadProbe, PlanMaterializer, SandboxPorts,
};

/// Exec tool names served by the daemon `ExecuteTool` RPC for workspace/sandbox sessions.
///
/// Must stay in sync with `tddy_daemon::tool_catalog::tool_catalog`.
pub fn workspace_exec_tool_names() -> &'static [&'static str] {
    &[
        "Read",
        "Write",
        "StrReplace",
        "Delete",
        "Grep",
        "Glob",
        "Shell",
        "Await",
        "ReadLints",
        "SemanticSearch",
    ]
}

/// Spawn a process inside a platform sandbox.
///
/// On macOS, callers should use `tddy_sandbox_darwin::spawn` directly.
/// This facade returns [`SandboxError::Unsupported`] on all platforms.
pub fn spawn(spec: SandboxSpec) -> Result<SandboxHandle, SandboxError> {
    let _ = spec;
    Err(SandboxError::Unsupported {
        platform: std::env::consts::OS.to_string(),
        message: "use tddy_sandbox_darwin::spawn on macOS".to_string(),
    })
}
