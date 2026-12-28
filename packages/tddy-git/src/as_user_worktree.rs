//! Local-repository git worktree operations driven through a [`RemoteShell`]
//! (`#supervised-rpi5 4/5`).
//!
//! On a supervised host (`DAEMON_USER=tddy` != `os_user=mantas`), the daemon cannot traverse
//! `0700 /home/mantas`, cannot open `mantas`'s ssh-agent socket, and triggers git's safe-directory
//! check if it invokes `git` in-process. Driving the exact same git worktree operations through
//! `OsUserShell` (`RemoteShell`) executes every command as `os_user` while leaving session-dir
//! changeset management in the daemon.

use std::path::{Path, PathBuf};

use tddy_remote_shell_api::api::{ExecOutput, ExecRequest, RemoteShell};

/// POSIX single-quote `value` for a `/bin/sh -c` command line.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Run `command` through `shell`, mapping transport failures to `String`.
async fn exec(shell: &dyn RemoteShell, command: String) -> Result<ExecOutput, String> {
    shell
        .exec(ExecRequest::new(command))
        .await
        .map_err(|e| e.to_string())
}

/// Run `command` and require exit 0; the error carries stderr.
async fn exec_ok(shell: &dyn RemoteShell, command: String) -> Result<ExecOutput, String> {
    let out = exec(shell, command).await?;
    if out.status != 0 {
        return Err(format!(
            "command failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out)
}

fn stdout_trimmed(out: &ExecOutput) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Check whether `repo_root` exists as a directory from `shell`'s OS-user vantage point.
pub async fn check_repo_dir_exists(
    shell: &dyn RemoteShell,
    repo_root: &Path,
) -> Result<bool, String> {
    let out = exec(
        shell,
        format!("[ -d {} ]", shell_quote(&path_str(repo_root))),
    )
    .await?;
    Ok(out.status == 0)
}

/// Resolve the default integration base ref (`origin/master`, `origin/main`, `origin/HEAD`, or
/// detected remote) inside `repo_root` through `shell`.
pub async fn resolve_default_base_ref_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
) -> Result<String, String> {
    let repo = shell_quote(&path_str(repo_root));
    // Detect the remote from the main worktree's upstream, falling back to `origin`.
    let remote = match exec(
        shell,
        format!("git -C {repo} rev-parse --abbrev-ref '@{{upstream}}'"),
    )
    .await
    {
        Ok(out) if out.status == 0 => {
            let upstream = stdout_trimmed(&out);
            match upstream.split_once('/') {
                Some((remote, _)) if !remote.is_empty() && upstream != "HEAD" => remote.to_string(),
                _ => "origin".to_string(),
            }
        }
        _ => "origin".to_string(),
    };
    // Fetch the remote, mirroring the in-process resolver.
    exec_ok(
        shell,
        format!(
            "GIT_TERMINAL_PROMPT=0 git -C {repo} fetch {}",
            shell_quote(&remote)
        ),
    )
    .await
    .map_err(|e| format!("git fetch {remote} failed: {e}"))?;
    for candidate in [format!("{remote}/master"), format!("{remote}/main")] {
        let probe = exec(
            shell,
            format!(
                "git -C {repo} rev-parse --verify {}",
                shell_quote(&candidate)
            ),
        )
        .await?;
        if probe.status == 0 {
            return Ok(candidate);
        }
    }
    let head_ref = format!("refs/remotes/{remote}/HEAD");
    if let Ok(out) = exec(
        shell,
        format!("git -C {repo} symbolic-ref -q {}", shell_quote(&head_ref)),
    )
    .await
    {
        if out.status == 0 {
            let sym = stdout_trimmed(&out);
            if let Some(rest) = sym.strip_prefix("refs/remotes/") {
                if rest.contains('/') {
                    return Ok(rest.to_string());
                }
            }
        }
    }
    Err(format!(
        "could not resolve integration base ref: no {remote}/master, {remote}/main, or {remote}/HEAD"
    ))
}

/// Fetch `ref_spec` in `repo_root` through `shell` with `GIT_TERMINAL_PROMPT=0`.
pub async fn fetch_ref_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    ref_spec: &str,
) -> Result<(), String> {
    let (remote, branch_path) = ref_spec
        .split_once('/')
        .ok_or_else(|| format!("ref must be <remote>/<branch>: {ref_spec}"))?;
    exec_ok(
        shell,
        format!(
            "GIT_TERMINAL_PROMPT=0 git -C {} fetch {} {}",
            shell_quote(&path_str(repo_root)),
            shell_quote(remote),
            shell_quote(branch_path)
        ),
    )
    .await
    .map_err(|e| format!("git fetch {remote} {branch_path} failed: {e}"))?;
    Ok(())
}

/// Parse `git worktree list --porcelain` stdout to find an existing worktree checked out on
/// `refs/heads/<branch>`.
#[must_use]
pub fn parse_worktree_list_porcelain(stdout: &str, branch: &str) -> Option<PathBuf> {
    let want = format!("refs/heads/{branch}");
    let mut current: Option<PathBuf> = None;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("worktree ") {
            current = Some(PathBuf::from(rest.trim()));
        } else if let Some(rest) = line.strip_prefix("branch ") {
            if rest.trim() == want {
                return current;
            }
        } else if line.trim().is_empty() {
            current = None;
        }
    }
    None
}

/// Look up an existing worktree for `branch` in `repo_root` through `shell`.
pub async fn find_existing_worktree_for_branch_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    branch: &str,
) -> Result<Option<PathBuf>, String> {
    let out = exec_ok(
        shell,
        format!(
            "git -C {} worktree list --porcelain",
            shell_quote(&path_str(repo_root))
        ),
    )
    .await?;
    Ok(parse_worktree_list_porcelain(
        &String::from_utf8_lossy(&out.stdout),
        branch,
    ))
}

const MAX_WORKTREE_RETRIES: u32 = 20;

async fn worktree_add_new_branch_once(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    worktree_path: &Path,
    branch: &str,
    base_ref: Option<&str>,
) -> Result<(), String> {
    let mut command = format!(
        "git -C {} worktree add {} -b {}",
        shell_quote(&path_str(repo_root)),
        shell_quote(&path_str(worktree_path)),
        shell_quote(branch)
    );
    if let Some(base) = base_ref {
        command.push_str(&format!(" {}", shell_quote(base)));
    }
    let out = exec(shell, command).await?;
    if out.status == 0 {
        return Ok(());
    }
    Err(format!(
        "git worktree add failed: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    ))
}

/// Create a new branch worktree under `<repo_root>/.worktrees/<worktree_name>` through `shell`,
/// retrying with a collision suffix if `branch` already exists. Returns `(worktree_path, actual_branch)`.
pub async fn create_worktree_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    worktree_name: &str,
    branch: &str,
    base_ref: Option<&str>,
) -> Result<(PathBuf, String), String> {
    let worktrees = repo_root.join(".worktrees");
    exec_ok(
        shell,
        format!("mkdir -p {}", shell_quote(&path_str(&worktrees))),
    )
    .await?;
    let worktree_path = worktrees.join(worktree_name);
    match worktree_add_new_branch_once(shell, repo_root, &worktree_path, branch, base_ref).await {
        Ok(()) => return Ok((worktree_path, branch.to_string())),
        Err(e) if e.contains("already exists") => {}
        Err(e) => return Err(e),
    }
    for i in 1..=MAX_WORKTREE_RETRIES {
        let suffixed_branch = format!("{branch}-{i}");
        let suffixed_name = format!("{worktree_name}-{i}");
        let suffixed_path = worktrees.join(&suffixed_name);
        match worktree_add_new_branch_once(
            shell,
            repo_root,
            &suffixed_path,
            &suffixed_branch,
            base_ref,
        )
        .await
        {
            Ok(()) => return Ok((suffixed_path, suffixed_branch)),
            Err(e) if e.contains("already exists") => continue,
            Err(e) => return Err(e),
        }
    }
    Err(format!(
        "exhausted {MAX_WORKTREE_RETRIES} retries for branch {branch:?}"
    ))
}

/// Add a worktree for an existing branch under `<repo_root>/.worktrees/<worktree_name>` through `shell`.
pub async fn add_worktree_for_existing_branch_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    worktree_name: &str,
    branch: &str,
) -> Result<PathBuf, String> {
    let worktrees = repo_root.join(".worktrees");
    exec_ok(
        shell,
        format!("mkdir -p {}", shell_quote(&path_str(&worktrees))),
    )
    .await?;
    let worktree_path = worktrees.join(worktree_name);
    let repo = shell_quote(&path_str(repo_root));
    let out = exec(
        shell,
        format!(
            "git -C {repo} worktree add {} {}",
            shell_quote(&path_str(&worktree_path)),
            shell_quote(branch)
        ),
    )
    .await?;
    if out.status == 0 {
        return Ok(worktree_path);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let branch_in_use = stderr.contains("already used")
        || stderr.contains("is already checked out")
        || stderr.to_lowercase().contains("already");
    if !branch_in_use {
        return Err(format!("git worktree add failed: {}", stderr.trim()));
    }
    // Detach at the branch tip, then switch onto the branch ignoring other worktrees.
    let rev_out = exec_ok(
        shell,
        format!(
            "git -C {repo} rev-parse --verify {}",
            shell_quote(&format!("refs/heads/{branch}"))
        ),
    )
    .await?;
    let rev = stdout_trimmed(&rev_out);
    exec_ok(
        shell,
        format!(
            "git -C {repo} worktree add --detach {} {}",
            shell_quote(&path_str(&worktree_path)),
            shell_quote(&rev)
        ),
    )
    .await?;
    exec_ok(
        shell,
        format!(
            "git -C {} switch --ignore-other-worktrees {}",
            shell_quote(&path_str(&worktree_path)),
            shell_quote(branch)
        ),
    )
    .await?;
    Ok(worktree_path)
}

/// Cut or reuse a detached session home worktree under
/// `<repo_root>/.worktrees/<project_id>/homes/<session_id>` at `trunk_ref` through `shell`.
pub async fn ensure_home_worktree_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    project_id: &str,
    session_id: &str,
    trunk_ref: &str,
) -> Result<PathBuf, String> {
    let home = repo_root
        .join(".worktrees")
        .join(project_id)
        .join("homes")
        .join(session_id);
    if check_repo_dir_exists(shell, &home).await? {
        // Reuse only when git lists it as a worktree of this repo.
        let listing = exec_ok(
            shell,
            format!(
                "git -C {} worktree list --porcelain",
                shell_quote(&path_str(repo_root))
            ),
        )
        .await?;
        let listed = String::from_utf8_lossy(&listing.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .any(|listed| Path::new(listed.trim()) == home.as_path());
        if listed {
            return Ok(home);
        }
        return Err(format!(
            "{} exists and is not the home worktree",
            home.display()
        ));
    }
    if trunk_ref.contains('/') {
        // Best-effort fetch shape mirrors `home_worktree::fetch_ref`; a local ref has
        // nothing to fetch and `fetch_ref_via_shell` would still succeed via the remote
        // split, so only fetch when the ref names a remote branch.
        let _ = fetch_ref_via_shell(shell, repo_root, trunk_ref).await;
    }
    if let Some(parent) = home.parent() {
        exec_ok(
            shell,
            format!("mkdir -p {}", shell_quote(&path_str(parent))),
        )
        .await?;
    }
    exec_ok(
        shell,
        format!(
            "git -C {} worktree add --detach {} {}",
            shell_quote(&path_str(repo_root)),
            shell_quote(&path_str(&home)),
            shell_quote(trunk_ref)
        ),
    )
    .await?;
    Ok(home)
}

/// Push `branch` to `remote` (`git -C <worktree> push -u <remote> <branch>`) through `shell`.
pub async fn push_branch_via_shell(
    shell: &dyn RemoteShell,
    worktree_path: &Path,
    remote: &str,
    branch: &str,
) -> Result<(), String> {
    exec_ok(
        shell,
        format!(
            "GIT_TERMINAL_PROMPT=0 git -C {} push -u {} {}",
            shell_quote(&path_str(worktree_path)),
            shell_quote(remote),
            shell_quote(branch)
        ),
    )
    .await
    .map_err(|e| format!("git push -u {remote} {branch} failed: {e}"))?;
    Ok(())
}

/// Read `(head_sha, branch_name)` of `worktree_path` through `shell`.
pub async fn read_worktree_head_and_branch_via_shell(
    shell: &dyn RemoteShell,
    worktree_path: &Path,
) -> Result<(String, String), String> {
    let wt = shell_quote(&path_str(worktree_path));
    let head = exec_ok(shell, format!("git -C {wt} rev-parse HEAD")).await?;
    let branch = exec_ok(shell, format!("git -C {wt} rev-parse --abbrev-ref HEAD")).await?;
    Ok((stdout_trimmed(&head), stdout_trimmed(&branch)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_worktree_list_porcelain_matches_exact_branch_ref() {
        // Given porcelain output with main checkout and two linked worktrees
        let stdout = "\
worktree /home/mantas/repos/app
HEAD 1111111111111111111111111111111111111111
branch refs/heads/master

worktree /home/mantas/repos/app/.worktrees/feat-a
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feature/a

worktree /home/mantas/repos/app/.worktrees/feat-a-2
HEAD 3333333333333333333333333333333333333333
branch refs/heads/feature/a-2
";

        // When searching for `feature/a`
        let found = parse_worktree_list_porcelain(stdout, "feature/a");

        // Then only the exact branch worktree path is returned (not `feature/a-2`)
        assert_eq!(
            found,
            Some(PathBuf::from("/home/mantas/repos/app/.worktrees/feat-a"))
        );
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
        assert_eq!(shell_quote("/plain/path"), "'/plain/path'");
    }

    #[test]
    fn parse_worktree_list_porcelain_returns_none_for_missing_branch() {
        let stdout = "worktree /repo\nHEAD abc\nbranch refs/heads/master\n";
        assert_eq!(parse_worktree_list_porcelain(stdout, "feature/nope"), None);
    }
}
