//! The interface of `tddy-sandbox`: the plan and spec values a caller assembles a jail from
//! ([`builder`]), the egress policy its shim enforces ([`network`]), the error the operations
//! report. Holds values and pure rules only — no I/O,
//! no spawn, no deep-module edge.
//!
//! The plan values, the host-effect ports and the copy, symlink and secret values they are asked
//! about are the contract crate `tddy-sandbox-contract`, re-exported here so a caller that may not
//! depend on the implementation reaches everything from one crate.
//!
//! The pure rules below these values (context matching, manifests, links, the preamble, the read
//! baseline, the egress-log path, the session id, and the child-process handle) are the library
//! `tddy-sandbox-rules`, re-exported here so a caller that may not depend on the implementation
//! reaches everything from one crate.

pub use tddy_sandbox_contract::{builder, error, network};

pub use crate::api::builder::{
    CgroupConfig, EnvSpec, MachPolicy, MountSpec, NetworkSpec, PolicySpec, ResourceLimits,
    SandboxBuilder, SandboxPlan, SandboxSpec,
};
pub use crate::api::error::SandboxError;
pub use crate::api::network::{EgressPolicy, EgressPolicyArgError, HostPattern};
pub use tddy_sandbox_contract::ports;
pub use tddy_sandbox_contract::ports::{
    ContextAllowList, ContextDirBuilder, ContextTree, ExecReadProbe, PlanMaterializer, SandboxPorts,
};
pub use tddy_sandbox_contract::{CopySpec, SecretSource, SecretSpec, SymlinkSpec};

// The pure rules and the child-process handle: the library below this interface.
// Named one by one: the library also holds functions that act on a jail's files and environment,
// which an interface does not carry. Their callers name the library.
pub use tddy_sandbox_rules::{
    allow_listed_link, could_contain_matches, diff_manifests, egress_log_path,
    followed_preamble_target, hex_of, is_excluded, is_preamble_path, is_reached_through_link,
    is_withheld_from_links, is_withheld_through_a_link, managed_codebase_preamble,
    matches_any_exclusion, matches_context_globs, names_a_link, normalize_context_path,
    normalized_context_path, prepend_preamble, relative_link_target, root_relative,
    session_id_from, sha256_hex, system_baseline_reads, with_compiled_pattern, with_stale_marker,
    without_stale_marker, ContextEntry, ContextLink, ContextManifest, ContextReach, ManifestDiff,
    ReadKind, ReadReason, ReadSpec, SandboxHandle, SubagentReplacement, ALLOW_MATCH_OPTIONS,
    CONTEXT_EXCLUDE_GLOBS, CONTEXT_SECRET_GLOBS, EXCLUDE_MATCH_OPTIONS, MANAGED_CODEBASE_PREAMBLE,
    SANDBOX_EXEC_STDERR_LOG, SANDBOX_EXEC_STDOUT_LOG, SANDBOX_RUNNER_FAILURE, SANDBOX_RUNNER_LOG,
    SANDBOX_SPAWN_MANIFEST,
};
