//! The pure rules of `tddy-sandbox`: the context glob and path matching, the context manifest and
//! its diff, the link rules, the managed-codebase preamble, the read baseline, the egress log, the jail
//! environment, the session id from a lookup, and the child-process handle.
//!
//! A library: no file I/O but through the filesystem port, no jail decision, no state beyond the compiled-glob memo. The
//! deep module `tddy-sandbox` re-exports it (through its `:api` and at its own root), so callers
//! that need only these rules never depend on the implementation.

pub mod context;
pub mod egress_log;
pub mod handle;
pub mod jail_env;
pub mod links;
pub mod preamble;
pub mod reach;
pub mod reads;
pub mod session;

pub use context::{
    could_contain_matches, diff_manifests, hex_of, is_excluded, matches_any_exclusion,
    matches_context_globs, normalize_context_path, normalized_context_path, sha256_hex,
    with_compiled_pattern, ContextEntry, ContextManifest, ManifestDiff, ALLOW_MATCH_OPTIONS,
    CONTEXT_EXCLUDE_GLOBS, EXCLUDE_MATCH_OPTIONS,
};
pub use egress_log::{
    append_line_on, egress_log_path, format_egress_logs_on, format_sandbox_diagnostics_on,
    SANDBOX_EXEC_STDERR_LOG, SANDBOX_EXEC_STDOUT_LOG, SANDBOX_RUNNER_FAILURE, SANDBOX_RUNNER_LOG,
    SANDBOX_SPAWN_MANIFEST,
};
pub use handle::SandboxHandle;
pub use jail_env::{process_jail_env, scratch_runner_env};
pub use links::{
    allow_listed_link, followed_preamble_target, is_preamble_path, is_reached_through_link,
    is_withheld_from_links, is_withheld_through_a_link, names_a_link, relative_link_target,
    ContextLink, CONTEXT_SECRET_GLOBS,
};
pub use preamble::{
    managed_codebase_preamble, prepend_preamble, with_stale_marker, without_stale_marker,
    SubagentReplacement, MANAGED_CODEBASE_PREAMBLE,
};
pub use reach::{root_relative, ContextReach};
pub use reads::{system_baseline_reads, ReadKind, ReadReason, ReadSpec};
pub use session::session_id_from;
