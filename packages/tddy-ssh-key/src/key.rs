//! Which key ssh would use, where it is loaded, and why it cannot be used.

use std::fmt;
use std::path::PathBuf;

use tddy_remote_shell::ShellAddress;
use tddy_rpc::Status;

use crate::lifetime::KeyLifetime;

/// Where ssh is going, as the operation's own ssh will be invoked: the host and the options placed
/// before it (`-p 2222`, `-i <key>`, `-o IdentityFile=…`, `-F <config>`).
///
/// The key check asks `ssh -G <options> <host>` which identity files ssh would try, so the options
/// must be the ones the operation's ssh is given — `daemon.yaml`'s `git.ssh_command`, or what git
/// hands `GIT_SSH_COMMAND` — or the check would look at a different key than the one used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshDestination {
    pub host: String,
    pub options: Vec<String>,
}

impl SshDestination {
    /// `host`, with no options.
    #[must_use]
    pub fn to(host: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            options: Vec::new(),
        }
    }

    /// This destination with `options` placed before the host.
    #[must_use]
    pub fn with_options(mut self, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }

    /// The host a git remote URL reaches over SSH — `github.com` for `git@github.com:org/repo.git`,
    /// `git.example.com` for `ssh://git@git.example.com:2222/org/repo.git`, its port as `-p` —
    /// or `None` for a remote that is not reached over SSH (`https://`, `file://`, a local path).
    #[must_use]
    pub fn of_git_url(git_url: &str) -> Option<Self> {
        // TODO(agent-key-loader): implement — moves here from `target_git_key::git_ssh_host_of`.
        let _ = git_url;
        todo!("agent-key-loader: SshDestination::of_git_url")
    }
}

/// The machine a key is loaded on, which decides what the loader may write there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySite {
    /// A target: the askpass helper is written to the login's `~/.ssh/tddy-askpass-stdin`, and the
    /// agent found is pinned at `tddy_remote_shell::TDDY_AGENT_LINK` (#1104's behaviour).
    Target,
    /// The daemon host, as the session's OS user: `askpass` is the installed `tddy-askpass`
    /// (a stdin relay), and nothing is written into the user's home.
    DaemonHost { askpass: PathBuf },
}

/// How a key is loaded once the operator has answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyLoading {
    pub lifetime: KeyLifetime,
    pub site: KeySite,
}

/// How ssh will authenticate without asking anyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitKey {
    /// The remote is not reached over SSH: no key is involved.
    NotOverSsh,
    /// `key` opens without a passphrase.
    NoPassphrase { key: String },
    /// `key` has a passphrase and the agent at `agent` holds it.
    InAgent { key: String, agent: String },
    /// No identity file exists, and the agent at `agent` holds identities, which ssh offers.
    AgentIdentity { agent: String },
    /// The shell forwards the operator's own agent: nothing on the machine is checked (#1102).
    ForwardedAgent,
}

/// Why a key cannot be used, and what fixes it.
///
/// Every variant names the machine (as its shell's address), the ssh host and, where one is
/// involved, the key — so the operator can act without reading a log. None carries a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyRefusal {
    /// No identity file ssh would try exists, and no agent holds an identity.
    NoKey {
        shell: ShellAddress,
        ssh_host: String,
    },
    /// `key` has a passphrase, and no ssh-agent is reachable to hold it unlocked.
    PassphraseWithoutAgent {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
    },
    /// `key` has a passphrase, and the agent at `agent` does not hold it — what asking answers.
    NotLoaded {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
        agent: String,
    },
    /// `key` has a passphrase and no `.pub` beside it, so whether the agent holds it cannot be
    /// told.
    NoPublicHalf {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
        agent: String,
    },
    /// The operator was asked and nobody answered within the wait.
    Unanswered {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
    },
    /// The operator cancelled, or the prompt could not be raised: `reason`, never a secret.
    NotAnswered {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
        reason: String,
    },
    /// [`crate::MAX_PASSPHRASE_TRIES`] passphrases in a row did not unlock `key`.
    WrongPassphrases {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
    },
    /// `ssh-add` failed for a reason other than the passphrase: its own words (a stderr tail).
    LoadFailed {
        shell: ShellAddress,
        ssh_host: String,
        key: String,
        agent: String,
        why: String,
    },
    /// The machine could not be reached, or a probe could not run: the transport's reason.
    Unreachable { shell: ShellAddress, reason: String },
}

impl fmt::Display for KeyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // TODO(agent-key-loader): implement — the texts move here from `TargetKeyRefusal`, with the
        // fix worded for the machine (`ssh-add <key>` on the target, or as the OS user here).
        let _ = f;
        todo!("agent-key-loader: KeyRefusal's Display")
    }
}

impl std::error::Error for KeyRefusal {}

impl KeyRefusal {
    /// The refusal a start or an RPC returns: `UNAVAILABLE` for [`Self::Unreachable`],
    /// `FAILED_PRECONDITION` carrying [`fmt::Display`]'s text for every other variant.
    #[must_use]
    pub fn status(&self) -> Status {
        // TODO(agent-key-loader): implement
        todo!("agent-key-loader: KeyRefusal::status")
    }
}
