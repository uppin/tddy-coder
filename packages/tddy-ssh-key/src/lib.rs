//! The one way tddy turns a locked SSH key into a usable one (`#key-unlock` 1/7).
//!
//! Check the key ssh would use; when it has a passphrase and no agent holds it, ask the session's
//! GitHub user through the host prompts; load it into the key's own ssh-agent with
//! `ssh-add -t <lifetime>` (run by tddy, never suggested to the person), the passphrase on the
//! askpass helper's stdin only; check again. Then
//! the operation's ssh runs in batch mode. No ssh process is ever given a passphrase, and no
//! process the operation starts holds a token that could ask for one.
//!
//! The same loader serves the daemon host — run as the session's OS user through
//! `tddy-spawn`'s `OsUserShell` — and a target, through its `RemoteShell`.
//!
//! Starts an ssh-agent only on a target that has none and only when the operator can be asked for
//! the passphrase (`~/.ssh/agent.sock`); never stores a passphrase.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-agent-key-loader-prd.md

mod key_settle;
mod settle;
mod target_git_key;

// The interface: the `tddy_ssh_key_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use api::{
    AskpassOutcome, GitKey, KeyLifetime, KeyLoading, KeyOperation, KeyPrompting, KeyRefusal,
    KeySettler, KeySite, OperatorPassphrase, Passphrase, PassphraseRequest, PromptContext,
    PromptWait, SshDestination, MAX_PASSPHRASE_TRIES,
};
pub use tddy_ssh_key_api::api;

// The login-run library is the crate's own part (`tddy-ssh-key-login-run`); the crate keeps the
// `login_run::` path its callers use.
pub use tddy_ssh_key_login_run as login_run;

pub use settle::{settle_git_key, settle_key_for_ssh_host, SshKeyLoader};
