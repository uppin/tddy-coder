//! Whether an orchestrator's home worktree is at the tip of its project's trunk, and bringing it
//! there (`#orchestra` 4/9). The orchestrator runs both itself, by tool, before it plans or starts
//! work: nothing here runs on a timer.
//!
//! Freshness fetches the trunk's branch from its remote first, so `behind` counts what has landed
//! since — not what had landed at the last fetch. A refresh is only ever a fast-forward; a home with
//! commits of its own is refused, never reset.

use std::path::Path;
use tddy_git_contract::{
    BaseFreshness, CutBase, RefreshRefusal, CUT_BASE_BEHIND_ARGS, CUT_BASE_COMMIT_ARGS,
};
use tddy_git_exec_contract::GitProgram;

/// Fetch `trunk_ref`'s branch and report where `home` stands against it.
pub fn base_freshness(
    git: &GitProgram,
    home: &Path,
    trunk_ref: &str,
) -> Result<BaseFreshness, String> {
    crate::home_worktree::fetch_ref(git, home, trunk_ref).map_err(|e| e.to_string())?;
    standing(git, home, trunk_ref)
}

/// Fetch `trunk_ref`'s branch and fast-forward `home` to it, reporting where it then stands.
pub fn refresh_home(
    git: &GitProgram,
    home: &Path,
    trunk_ref: &str,
) -> Result<BaseFreshness, RefreshRefusal> {
    crate::home_worktree::fetch_ref(git, home, trunk_ref)
        .map_err(|e| RefreshRefusal::Git(e.to_string()))?;
    let at = standing(git, home, trunk_ref).map_err(RefreshRefusal::Git)?;
    if at.ahead > 0 {
        return Err(RefreshRefusal::Diverged(at));
    }
    if at.behind > 0 {
        crate::home_worktree::git_in(git, home, &["merge", "--ff-only", trunk_ref])
            .map_err(|e| RefreshRefusal::Git(e.to_string()))?;
    }
    standing(git, home, trunk_ref).map_err(RefreshRefusal::Git)
}

/// Where `home` stands against `trunk_ref` as it resolves now (no fetch).
fn standing(git: &GitProgram, home: &Path, trunk_ref: &str) -> Result<BaseFreshness, String> {
    use crate::home_worktree::git_in;
    let rev = |spec: &str| {
        git_in(
            git,
            home,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{spec}^{{commit}}"),
            ],
        )
        .map_err(|e| format!("{spec} does not resolve: {e}"))
    };
    let home_commit = rev("HEAD")?;
    let remote_tip = rev(trunk_ref)?;
    let counts = git_in(
        git,
        home,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("HEAD...{trunk_ref}"),
        ],
    )
    .map_err(|e| e.to_string())?;
    let mut parts = counts.split_whitespace().map(|n| n.parse::<u32>());
    let (Some(Ok(ahead)), Some(Ok(behind))) = (parts.next(), parts.next()) else {
        return Err(format!("unreadable ahead/behind counts: {counts}"));
    };
    Ok(BaseFreshness {
        trunk_ref: trunk_ref.to_string(),
        home_commit,
        remote_tip,
        ahead,
        behind,
        fetched_at_unix_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    })
}

/// Read `worktree`'s cut base. A branch with no upstream has no remote tip to be behind, so it is
/// zero behind; a worktree whose `HEAD` cannot be read, or an upstream count that is not a number,
/// is an error.
pub fn cut_base_of_worktree(git: &GitProgram, worktree: &Path) -> Result<CutBase, String> {
    use crate::home_worktree::git_in;
    let commit = git_in(git, worktree, &CUT_BASE_COMMIT_ARGS).map_err(|e| e.to_string())?;
    let behind = match git_in(git, worktree, &CUT_BASE_BEHIND_ARGS) {
        Ok(count) => count
            .parse()
            .map_err(|_| format!("unreadable behind count: {count}"))?,
        Err(_no_upstream) => 0,
    };
    Ok(CutBase { commit, behind })
}

/// The branch checked out in `worktree`.
pub fn branch_of_worktree(git: &GitProgram, worktree: &Path) -> Result<String, String> {
    crate::home_worktree::git_in(git, worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map_err(|e| e.to_string())
}
