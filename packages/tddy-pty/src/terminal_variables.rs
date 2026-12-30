//! The terminal a PTY child is told it runs in. Kept apart from `runtime.rs`, which is over its
//! length budget (`docs/code-issues/oversized-file-runtime.md`).

use portable_pty::CommandBuilder;

use crate::api::TERMINAL_VARIABLES;

/// Set [`TERMINAL_VARIABLES`] on a PTY child.
pub(crate) fn set_terminal_variables(cmd: &mut CommandBuilder) {
    for (name, value) in TERMINAL_VARIABLES {
        cmd.env(name, value);
    }
}
