//! Pure branch and ref-name rules of a git caller: local-name derivation, ref validation and
//! slugs. None of these spawn `git`, so they live in the interface as free functions.

/// The fallback integration base ref named when no default can be resolved: the last-resort
/// default a worktree is cut from.
pub const FALLBACK_DEFAULT_INTEGRATION_BASE_REF: &str = "origin/master";

/// Legacy alias for [`FALLBACK_DEFAULT_INTEGRATION_BASE_REF`]; kept for callers that documented the
/// old name.
#[deprecated(note = "use FALLBACK_DEFAULT_INTEGRATION_BASE_REF")]
pub const DOCUMENTED_DEFAULT_INTEGRATION_BASE_REF: &str = FALLBACK_DEFAULT_INTEGRATION_BASE_REF;

/// The local branch name behind a `<remote>/<branch>` reference: strips one leading
/// `<remote>/` when present, and leaves any other name (already local, or carrying a different
/// remote prefix) unchanged.
///
/// Exactly one leading `<remote>/` is stripped: a repository may legitimately hold a local branch
/// whose name starts with `<remote>/`, and stripping repeatedly would rename it.
#[must_use]
pub fn local_branch_name_for_remote<'a>(reference: &'a str, remote: &str) -> &'a str {
    let reference = reference.trim();
    let prefix = format!("{remote}/");
    reference.strip_prefix(&prefix).unwrap_or(reference)
}

/// The local branch name behind a branch reference offered by a remote-branch picker.
///
/// Branch *pickers* deal in remote-tracking names — `list_recent_remote_branches` reads
/// `refs/remotes/<remote>`, so `ListProjectBranches` (and the Telegram branch picker) offer
/// `<remote>/<branch>`. Everything that operates on a branch needs the local name instead:
/// `git worktree add <path> <remote>/feature/x` succeeds with a **detached HEAD**, so a session
/// started that way looks healthy while every commit it makes is unreachable, whereas the
/// unprefixed name makes git create or reuse the local branch that tracks `<remote>/feature/x`.
///
/// This legacy helper strips one leading `origin/` and is retained for the `origin` last-resort
/// fallback path. Code that has resolved the actual default remote should call
/// [`local_branch_name_for_remote`] instead so a non-`origin` remote is normalized correctly.
///
/// Exactly one leading prefix is stripped: a repository may legitimately hold
/// `refs/heads/origin/foo`, and stripping repeatedly would rename it.
#[must_use]
pub fn local_branch_name(reference: &str) -> &str {
    local_branch_name_for_remote(reference, "origin")
}

/// Characters that must never appear in a remote name or branch path segment passed to a `git`
/// invocation — they could widen a single `git fetch <remote> <path>` into something else.
const FORBIDDEN_REF_CHARS: [char; 7] = [';', '|', '&', '$', '`', '\n', '\r'];

/// Validates a remote name segment (the part before the first `/` in a remote-tracking ref):
/// non-empty, no whitespace, no `..`, no `--`, and none of [`FORBIDDEN_REF_CHARS`]. Pure string
/// rules — no git probe, so the remote is not required to exist in any particular repository.
fn validate_remote_segment(remote: &str) -> Result<(), String> {
    if remote.is_empty() {
        return Err("integration base ref must be <remote>/<branch>: remote is empty".to_string());
    }
    if remote.chars().any(|c| c.is_whitespace()) {
        return Err("integration base ref remote must not contain whitespace".to_string());
    }
    if remote.contains("..") {
        return Err("integration base ref remote must not contain `..`".to_string());
    }
    if remote.contains("--") {
        return Err("integration base ref remote must not contain `--`".to_string());
    }
    for forbidden in FORBIDDEN_REF_CHARS {
        if remote.contains(forbidden) {
            return Err(format!(
                "integration base ref remote contains forbidden character: {:?}",
                forbidden
            ));
        }
    }
    Ok(())
}

/// Validates a single branch path segment: non-empty, no whitespace, no `..`, no `--`, no
/// [`FORBIDDEN_REF_CHARS`].
fn validate_branch_segment(segment: &str) -> Result<(), String> {
    if segment.is_empty() {
        return Err("integration base ref must not contain empty path segments".to_string());
    }
    if segment.chars().any(|c| c.is_whitespace()) {
        return Err("integration base ref must not contain whitespace".to_string());
    }
    if segment.contains("..") {
        return Err("integration base ref must not contain `..`".to_string());
    }
    if segment.contains("--") {
        return Err("integration base ref must not contain `--`".to_string());
    }
    for forbidden in FORBIDDEN_REF_CHARS {
        if segment.contains(forbidden) {
            return Err(format!(
                "integration base ref contains forbidden character: {:?}",
                forbidden
            ));
        }
    }
    Ok(())
}

/// Splits a remote-tracking ref into `(remote, branch_path)` after validating the remote segment.
/// Returns `Err` when there is no `/` (no remote segment) or the remote segment is unsafe.
fn split_remote_ref(s: &str) -> Result<(&str, &str), String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("integration base ref must not be empty".to_string());
    }
    let Some((remote, rest)) = s.split_once('/') else {
        return Err("integration base ref must be <remote>/<branch-name>".to_string());
    };
    validate_remote_segment(remote)?;
    Ok((remote, rest))
}

/// Validates a per-project integration base ref: a single remote-tracking ref
/// `<remote>/<branch>` with no shell metacharacters or extra git arguments. The remote is not
/// required to be `origin` — any safe remote name is accepted (pure string rules, no git probe).
pub fn validate_integration_base_ref(s: &str) -> Result<(), String> {
    let (remote, rest) = split_remote_ref(s)?;
    if rest.is_empty() {
        return Err("integration base ref must be <remote>/<branch-name>".to_string());
    }
    if rest.contains('/') {
        return Err(
            "integration base ref must be a single remote branch segment: <remote>/<branch-name>"
                .to_string(),
        );
    }
    validate_branch_segment(rest)?;
    let _ = remote;
    Ok(())
}

/// Validates a chain-PR integration base ref: `<remote>/<branch-path>` where `<branch-path>` may
/// contain `/` (e.g. `upstream/feature/foo`). Rejects empty strings, shell metacharacters, and
/// `..`. The remote is not required to be `origin` — any safe remote name is accepted (pure string
/// rules, no git probe).
pub fn validate_chain_pr_integration_base_ref(s: &str) -> Result<(), String> {
    let (remote, rest) = split_remote_ref(s)?;
    if rest.is_empty() {
        return Err("chain PR integration base ref must be <remote>/<branch-path>".to_string());
    }
    for segment in rest.split('/') {
        validate_branch_segment(segment)?;
    }
    let _ = remote;
    Ok(())
}

/// The branch slug of `name`: lowercased, with every run of non-alphanumeric characters folded
/// to a single `-`.
pub fn slugify_for_branch(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
