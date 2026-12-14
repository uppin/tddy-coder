//! The target `tddy-tools` shim at launch time (#host-launch 4/5): the harness renders
//! the shim for the session — baked with its hook token and log paths — and installs
//! it into the session's own worktree before the agent starts, so the agent finds
//! `tddy-tools send` on its `PATH` and the shim's hook line is the follower's to read.
//!
//! One remote call: the install writes the script and reports the target's login
//! `PATH` on its stdout, which the launch prepends the shim's directory to. The
//! install is per session, never per host: two sessions share a target, and a shared
//! copy could only carry one session's hook token.

use tddy_remote_shell::{ExecRequest, RemoteShell};

/// What [`install_target_shim`] placed and found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShimInstall {
    /// The directory the shim was installed into, on the target.
    pub shim_dir: String,
    /// The target's login `PATH`, as the install call reported it: the launch prepends
    /// [`ShimInstall::shim_dir`] to it for the agent's environment.
    pub target_path: String,
}

/// Install the session's shim into its worktree on the target `shell` reaches:
/// `<worktree>/.tddy/bin/tddy-tools`, rendered for `hook_token` with the worktree's
/// hook log and message file baked in, made executable. One remote call, which also
/// reports the target's login `PATH` — read through a login shell, the way the agent's
/// own shell reads it, so prepending never drops what the target had.
pub async fn install_target_shim(
    shell: &dyn RemoteShell,
    worktree: &std::path::Path,
    hook_token: &str,
) -> Result<ShimInstall, String> {
    let shim_dir = tddy_host_roster::shim_dir_in_worktree(worktree)
        .to_string_lossy()
        .into_owned();
    let hook_log = tddy_core::remote_hook_log_in(worktree);
    let messages = tddy_core::remote_messages_file_in(worktree);
    let body = tddy_host_roster::tddy_tools_shim(hook_token, &hook_log, &messages);
    let output = shell
        .exec(ExecRequest::new(install_command(&shim_dir)).with_stdin(body))
        .await
        .map_err(|error| format!("the target tddy-tools shim was not installed: {error}"))?;
    if output.status != 0 {
        return Err(format!(
            "the target tddy-tools shim was not installed: {}",
            String::from_utf8_lossy(&output.stderr).trim(),
        ));
    }
    let target_path = String::from_utf8_lossy(&output.stdout).into_owned();
    if target_path.is_empty() {
        return Err("the target tddy-tools shim was not installed: the target reported no PATH"
            .to_string());
    }
    Ok(ShimInstall {
        shim_dir,
        target_path,
    })
}

/// The one install call: write the shim the launch renders to `shim_dir` from its
/// stdin, make it executable, and report the target's login `PATH` — the shell the
/// agent starts under, quoted so a space in the worktree installs literally.
pub fn install_command(shim_dir: &str) -> String {
    format!(
        "mkdir -p {dir} && cat > {dir}/{name} && chmod +x {dir}/{name} && sh -lc 'printf \"%s\" \"$PATH\"'",
        dir = crate::remote_hook_follower::shell_quote(shim_dir),
        name = tddy_host_roster::TDDY_TOOLS_SHIM_NAME,
    )
}

/// The agent's `PATH` with the shim on it: the shim's directory first, then `base` —
/// the target's own `PATH` when the launch queried it, or the `PATH` the session's
/// environment already carried.
pub fn shim_path_value(shim_dir: &str, base: &str) -> String {
    format!("{shim_dir}:{base}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_remote_shell::{ExecOutput, InMemoryShell, ShellCall};

    fn an_install() -> (InMemoryShell, String, String) {
        let shell = InMemoryShell::new("coder.remote-dev");
        let worktree = "/home/coder/work/tree";
        let hook_log = tddy_core::remote_hook_log_in(std::path::Path::new(worktree));
        let messages = tddy_core::remote_messages_file_in(std::path::Path::new(worktree));
        let body = tddy_host_roster::tddy_tools_shim("hook-token-1", &hook_log, &messages);
        shell.answers(
            install_command("/home/coder/work/tree/.tddy/bin"),
            ExecOutput::succeeded("/usr/bin:/bin"),
        );
        (shell, worktree.to_string(), body)
    }

    #[tokio::test]
    async fn installing_the_shim_writes_its_body_and_reports_the_targets_path() {
        // Given a target shell that reports its login PATH
        let (shell, worktree, body) = an_install();

        // When the session's shim is installed
        let install = install_target_shim(
            &shell,
            std::path::Path::new(&worktree),
            "hook-token-1",
        )
        .await
        .expect("the install succeeds");

        // Then the one call wrote the rendered shim and the PATH came back with it
        assert_eq!(
            install,
            ShimInstall {
                shim_dir: "/home/coder/work/tree/.tddy/bin".to_string(),
                target_path: "/usr/bin:/bin".to_string(),
            }
        );
        let calls = shell.calls();
        let [ShellCall::Exec(request)] = calls.as_slice() else {
            panic!("one install call: {calls:?}");
        };
        assert_eq!(
            request.stdin.clone().expect("the shim travels on stdin"),
            body.as_bytes()
        );
    }

    #[tokio::test]
    async fn a_failed_install_names_the_targets_reason() {
        // Given a target shell that refuses the install
        let shell = InMemoryShell::new("coder.remote-dev");
        shell.answers(
            install_command("/home/coder/work/tree/.tddy/bin"),
            ExecOutput {
                status: 1,
                stdout: Vec::new(),
                stderr: b"disk full".to_vec(),
            },
        );

        // When the session's shim is installed there
        let refused = install_target_shim(
            &shell,
            std::path::Path::new("/home/coder/work/tree"),
            "hook-token-1",
        )
        .await;

        // Then it fails in the target's words, instead of leaving a half-installed shim
        assert_eq!(
            refused,
            Err("the target tddy-tools shim was not installed: disk full".to_string())
        );
    }

    #[test]
    fn the_shim_dir_comes_first_on_the_agents_path() {
        assert_eq!(
            shim_path_value("/home/coder/tree/.tddy/bin", "/usr/bin:/bin"),
            "/home/coder/tree/.tddy/bin:/usr/bin:/bin"
        );
    }
}
