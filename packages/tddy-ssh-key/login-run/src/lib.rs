//! The command line that runs `inner` by a target's login shell, and the POSIX shell quoting it
//! needs. Stateless string shaping: no process, no I/O.

/// Escape a string for a single-quoted POSIX shell argument.
pub fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// `inner` run by the target's login shell: `exec "${SHELL:-/bin/sh}" -lc '<inner>'`, so a command
/// found only on the login `PATH` (tmux, the agent) is the one run.
pub fn target_login_run(inner: &str) -> String {
    format!(
        "exec \"${{SHELL:-/bin/sh}}\" -lc {}",
        shell_single_quote(inner)
    )
}

#[cfg(test)]
mod tests {
    use super::{shell_single_quote, target_login_run};

    #[test]
    fn a_word_with_no_quotes_is_wrapped_unescaped() {
        assert_eq!(shell_single_quote("tmux"), "'tmux'");
    }

    #[test]
    fn a_single_quote_is_closed_escaped_and_reopened() {
        assert_eq!(shell_single_quote("it's"), "'it'\"'\"'s'");
    }

    #[test]
    fn the_login_run_wraps_the_inner_command_quoted() {
        assert_eq!(
            target_login_run("printf hi"),
            "exec \"${SHELL:-/bin/sh}\" -lc 'printf hi'"
        );
    }
}
