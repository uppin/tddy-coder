//! How far two commits of a repository have diverged.

use std::path::Path;

use tddy_git_exec_contract::GitProgram;

/// `(behind, ahead)` — `git rev-list --left-right --count <base>...<head>` reports the base-only
/// count on the left and the head-only count on the right.
///
/// A reply that cannot be parsed is an error rather than a zero: `(0, 0)` is what a branch that is
/// perfectly in sync looks like, and reporting a failed count that way is the exact conflation this
/// module exists to prevent.
pub fn count_divergence(
    git: &GitProgram,
    repo_root: &Path,
    base_sha: &str,
    head_sha: &str,
) -> Result<(u32, u32), String> {
    let range = format!("{base_sha}...{head_sha}");
    let out = run_git(
        git,
        repo_root,
        &["rev-list", "--left-right", "--count", &range],
    )?;
    if !out.status.success() {
        return Err(format!(
            "git rev-list --left-right --count {range}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut counts = stdout.split_whitespace();
    let parsed = (|| {
        let behind = counts.next()?.parse().ok()?;
        let ahead = counts.next()?.parse().ok()?;
        Some((behind, ahead))
    })();
    parsed.ok_or_else(|| {
        format!(
            "git rev-list --left-right --count {range} reported '{}', which is not two counts",
            stdout.trim()
        )
    })
}

fn run_git(
    git: &GitProgram,
    repo_root: &Path,
    args: &[&str],
) -> Result<std::process::Output, String> {
    git.command()
        .current_dir(repo_root)
        .args(args)
        .output()
        .map_err(|e| format!("git {} in {}: {e}", args.join(" "), repo_root.display()))
}
