//! OpenSSH helpers for worktree operations on an SSH target.
//!
//! The code-managing daemon shells out to `ssh -o BatchMode=yes`; there is no fallback to the
//! host filesystem when the child fails.

// The shell quoting is the `tddy-ssh-key` login-run library's (once `tddy-core`'s, through this
// path); `tddy-core` re-exports it from here, so its callers keep their paths.
pub use tddy_ssh_key_login_run::shell_single_quote;
