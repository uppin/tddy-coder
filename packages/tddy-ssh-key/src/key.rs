//! Which key ssh would use, where it is loaded, and why it cannot be used.

use std::fmt;
use std::path::PathBuf;

use tddy_remote_shell_api::api::ShellAddress;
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
        if let Some(rest) = git_url.strip_prefix("ssh://") {
            // ssh://[user@]host[:port]/path
            let authority = rest.split('/').next()?;
            let user_host = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            let (host, port) = match user_host.rsplit_once(':') {
                Some((host, port)) if !host.is_empty() && is_a_port(port) => (host, Some(port)),
                _ => (user_host, None),
            };
            if host.is_empty() {
                return None;
            }
            return Some(
                Self::to(host).with_options(port.into_iter().flat_map(|port| ["-p", port])),
            );
        }
        if git_url.contains("://") {
            // https://, file://, git:// — not ssh's business.
            return None;
        }
        // scp-like: [user@]host:path
        let (user_host, _) = git_url.split_once(':')?;
        let host = user_host
            .rsplit_once('@')
            .map_or(user_host, |(_, host)| host);
        (!host.is_empty()).then(|| Self::to(host))
    }
}

/// The machine a key is loaded on, which decides what the loader may write there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySite {
    /// A target: the askpass helper is written to the login's `~/.ssh/tddy-askpass-stdin`, and the
    /// agent found is pinned at `tddy_remote_shell_api::api::TDDY_AGENT_LINK` (#1104's behaviour).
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
    /// The load into the agent failed for a reason other than the passphrase: its own words (a
    /// stderr tail).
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
        match self {
            Self::NoKey { shell, ssh_host } => write!(
                f,
                "the {shell}'s ssh config names no identity file that exists there and no \
                 ssh-agent on it holds an identity, so git cannot reach {ssh_host} on its own: \
                 give the machine a key, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::PassphraseWithoutAgent {
                shell,
                ssh_host,
                key,
            } => write!(
                f,
                "the {shell}'s key {key} has a passphrase and no ssh-agent on the machine holds \
                 it, so git cannot reach {ssh_host} on its own. Fixes: start again and answer \
                 tddy's passphrase prompt, give the key no passphrase, or Forward my SSH agent \
                 (forward_ssh_agent)"
            ),
            Self::NotLoaded {
                shell,
                ssh_host,
                key,
                agent,
            } => write!(
                f,
                "the {shell}'s key {key} has a passphrase and the ssh-agent at {agent} does not \
                 hold it, so git cannot reach {ssh_host} on its own. Fixes: start again and \
                 answer tddy's passphrase prompt, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::NoPublicHalf {
                shell,
                ssh_host,
                key,
                agent,
            } => write!(
                f,
                "the {shell}'s key {key} has a passphrase and no {key}.pub beside it, so whether \
                 the ssh-agent at {agent} holds it cannot be told; git cannot reach {ssh_host} on \
                 its own. Fixes: give the key its public half, or Forward my SSH agent \
                 (forward_ssh_agent)"
            ),
            Self::Unanswered {
                shell,
                ssh_host,
                key,
            } => write!(
                f,
                "nobody answered the passphrase for {key} on {shell}, so git cannot reach \
                 {ssh_host} on its own; Fixes: start again and answer tddy's passphrase prompt, \
                 or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::NotAnswered {
                shell,
                ssh_host,
                key,
                reason,
            } => write!(
                f,
                "the passphrase for {key} on {shell}, the key git needs to reach {ssh_host}, was \
                 not asked for: {reason}; Fixes: start again and answer tddy's passphrase prompt, \
                 or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::WrongPassphrases {
                shell,
                ssh_host,
                key,
            } => write!(
                f,
                "{key} on {shell} did not unlock with three passphrases, so git cannot reach \
                 {ssh_host} on its own; Fixes: start again and answer tddy's passphrase prompt \
                 with the key's passphrase, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::LoadFailed {
                shell,
                ssh_host,
                key,
                agent,
                why,
            } => write!(
                f,
                "tddy could not load {key} into the agent at {agent} on {shell}, so git cannot \
                 reach {ssh_host} on its own: {why}; Fixes: start again, or Forward my SSH agent \
                 (forward_ssh_agent)"
            ),
            Self::Unreachable { shell, reason } => {
                write!(f, "{shell} could not be asked about its keys: {reason}")
            }
        }
    }
}

impl std::error::Error for KeyRefusal {}

impl KeyRefusal {
    /// The refusal a start or an RPC returns: `UNAVAILABLE` for [`Self::Unreachable`],
    /// `FAILED_PRECONDITION` carrying [`fmt::Display`]'s text for every other variant.
    #[must_use]
    pub fn status(&self) -> Status {
        match self {
            Self::Unreachable { reason, .. } => Status::unavailable(reason.clone()),
            other => Status::failed_precondition(other.to_string()),
        }
    }
}

/// Whether `text` reads as a `ssh://` URL's port: only digits, and not empty.
fn is_a_port(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}
