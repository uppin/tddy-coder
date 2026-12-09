use tddy_core::shell_single_quote;

/// `inner` run by the target's login shell: `exec "${SHELL:-/bin/sh}" -lc '<inner>'`, so a command
/// found only on the login `PATH` (tmux, the agent) is the one run.
pub fn target_login_run(inner: &str) -> String {
    format!(
        "exec \"${{SHELL:-/bin/sh}}\" -lc {}",
        shell_single_quote(inner)
    )
}
