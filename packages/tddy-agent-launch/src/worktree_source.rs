/// Where a session's worktree comes from. A local client (e.g. tddy-sandbox-app) may send an explicit
/// `repo_path` to use directly; otherwise the worktree is resolved from a registered `project_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeSource {
    /// Use this local checkout path directly (client-supplied).
    RepoPath(std::path::PathBuf),
    /// Resolve from the registered project id.
    Project(String),
}

/// Pure: choose the worktree source for a session from the request's `repo_path` / `project_id`.
/// A non-empty `repo_path` wins (local-client path); otherwise fall back to `project_id`.
pub fn session_worktree_source(repo_path: &str, project_id: &str) -> WorktreeSource {
    if repo_path.is_empty() {
        WorktreeSource::Project(project_id.to_string())
    } else {
        WorktreeSource::RepoPath(std::path::PathBuf::from(repo_path))
    }
}

/// A start never places a session in a project's home area: the detached checkouts at
/// `<repo>/.worktrees/<project>/homes/<session_id>` (and the legacy shared `<project>/home`)
/// belong to the project-home or orchestrator sessions they were cut for. A start that names one
/// as its `repo_path` is refused, naming the home's session.
pub(crate) fn refuse_a_home_checkout_path(path: &std::path::Path) -> Result<(), tddy_rpc::Status> {
    if !tddy_git_api::api::is_home_checkout(path) {
        return Ok(());
    }
    let whose = match tddy_git_api::api::home_checkout_session_id(path) {
        Some(session_id) => format!(" — the home of session {session_id}"),
        None => " — the project's shared home".to_string(),
    };
    Err(tddy_rpc::Status::invalid_argument(format!(
        "repo_path {} is a project's home checkout{whose}: a session is never placed in \
         another session's home; start it on a branch or its own checkout instead",
        path.display()
    )))
}

/// Pure: assemble the pass-through argument tokens forwarded to the in-jail `claude` for a
/// sandboxed session, in the order `claude` must receive them.///
/// Client-supplied `claude_args` come first, verbatim (e.g. `--add-dir /foo`). A non-empty
/// `initial_prompt` is appended last as a trailing positional, so it lands as the first user turn
/// even when extra flags precede it; an empty/whitespace prompt is omitted. The runner wraps each
/// returned token in a `--claude-arg` occurrence and inserts them after `claude`'s fixed flags and
/// before the MCP allowlist args (see `SpawnClaudePtyParams::claude_args`), which keeps a trailing
/// positional a positional instead of being swallowed by the variadic `--mcp-config`.
pub fn sandbox_claude_passthrough_args(
    claude_args: &[String],
    initial_prompt: &str,
) -> Vec<String> {
    let mut out: Vec<String> = claude_args.to_vec();
    let prompt = initial_prompt.trim();
    if !prompt.is_empty() {
        out.push(prompt.to_string());
    }
    out
}

#[cfg(test)]
mod home_checkout_refusal_tests {
    use super::refuse_a_home_checkout_path;
    use std::path::Path;

    #[test]
    fn a_session_home_checkout_is_refused_naming_its_session() {
        // Given — another session's own home checkout under a project's home area
        let home = Path::new("/repo/.worktrees/qape/homes/orch-01a2b3c4");

        // When a start that named it as its checkout is judged
        let refused =
            refuse_a_home_checkout_path(home).map_err(|status| status.message().to_string());

        // Then the start is refused, naming the session whose home it is
        assert_eq!(
            refused,
            Err(
                "repo_path /repo/.worktrees/qape/homes/orch-01a2b3c4 is a project's home \
                 checkout — the home of session orch-01a2b3c4: a session is never placed in \
                 another session's home; start it on a branch or its own checkout instead"
                    .to_string()
            )
        );
    }

    #[test]
    fn the_legacy_shared_home_is_refused_without_a_session() {
        // Given — the shared home checkout projects cut before sessions had their own
        let home = Path::new("/repo/.worktrees/qape/home");

        // When a start that named it as its checkout is judged
        let refused =
            refuse_a_home_checkout_path(home).map_err(|status| status.message().to_string());

        // Then the start is refused, naming the shared home
        assert_eq!(
            refused,
            Err(
                "repo_path /repo/.worktrees/qape/home is a project's home checkout — the \
                 project's shared home: a session is never placed in another session's home; \
                 start it on a branch or its own checkout instead"
                    .to_string()
            )
        );
    }

    #[test]
    fn an_ordinary_checkout_is_accepted() {
        // Given — a checkout that is nobody's home
        let checkout = Path::new("/home/ada/qape");

        // When it is judged
        // Then it is accepted
        assert!(
            refuse_a_home_checkout_path(checkout).is_ok(),
            "an ordinary checkout is never refused as a home"
        );
    }

    #[test]
    fn a_branch_worktree_under_the_worktrees_root_is_accepted() {
        // Given — a worktree the daemon cuts for sessions, at `.worktrees/<name>` with no home
        // area below it
        let worktree = Path::new("/repo/.worktrees/feature-oauth");

        // When it is judged
        // Then it is accepted
        assert!(
            refuse_a_home_checkout_path(worktree).is_ok(),
            "a branch worktree is never refused as a home"
        );
    }

    #[test]
    fn a_home_area_that_names_no_session_is_not_a_sessions_home() {
        // Given — the homes area directory itself, or a checkout beside it
        let area = Path::new("/repo/.worktrees/qape/homes");

        // When it is judged
        // Then the area is not a session's home: it is not a checkout a start could be placed in
        assert!(
            refuse_a_home_checkout_path(area).is_ok(),
            "the homes area directory itself is not a session's home"
        );
    }
}
