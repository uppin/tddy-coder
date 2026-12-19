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

mod key;
pub mod key_settle;
mod lifetime;
pub mod login_run;
mod outcome;
mod prompt;
mod settle;
pub mod target_git_key;

pub use key::{GitKey, KeyLoading, KeyRefusal, KeySite, SshDestination};
pub use lifetime::KeyLifetime;
pub use outcome::{AskpassOutcome, Passphrase};
pub use prompt::{
    KeyOperation, KeyPrompting, OperatorPassphrase, PassphraseRequest, PromptContext, PromptWait,
};
pub use settle::{settle_git_key, settle_key_for_ssh_host, MAX_PASSPHRASE_TRIES};
