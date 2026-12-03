//! Whether a target session's git over SSH works without the operator's machine
//! (`#target-key` 1/3).
//!
//! A session on a target (an SSH alias, a Coder workspace) usually runs its agent in tmux, which
//! outlives every connection to it. A forwarded agent does not: it is removed with the connection.
//! So before a start or a resume, the target is asked whether the key git will use there works on
//! its own. Either:
//! - it has no passphrase, or
//! - it is already in an ssh-agent that lives on the target.
//!
//! What "the key" is comes from the target's own ssh config: `ssh -G <git host>` names the
//! identity files ssh would try. "The target's agent" is whatever answers there:
//! - the login's own `SSH_AUTH_SOCK` (nothing is forwarded by default);
//! - `$XDG_RUNTIME_DIR/ssh-agent.socket`;
//! - `$XDG_RUNTIME_DIR/gcr/ssh`;
//! - `$XDG_RUNTIME_DIR/openssh_agent`;
//! - `$HOME/.ssh/agent.sock`.
//!
//! The first one `ssh-add -l` reaches is used, and the check points
//! [`tddy_remote_shell::TDDY_AGENT_LINK`] at it, so every command the session runs there finds it
//! at one stable path.
//!
//! Nothing here starts an agent on the target, loads a key, or asks for a passphrase. A key that
//! cannot work on its own is refused ([`TargetKeyRefusal`]), naming the target, the git host, the
//! key and the fix.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md

use std::fmt;

use tddy_remote_shell::{RemoteShell, ShellAddress};
use tddy_rpc::Status;

/// How the target's git will authenticate over SSH without the operator's machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetGitKey {
    /// The remote is not reached over SSH (`https://`, a local path): no key is involved.
    NotOverSsh,
    /// `key`, a file on the target, opens without a passphrase.
    NoPassphrase { key: String },
    /// `key` has a passphrase and is already held by the target's agent at `agent`.
    InTargetAgent { key: String, agent: String },
    /// No identity file exists on the target, and the agent at `agent` holds identities, which ssh
    /// offers.
    AgentIdentity { agent: String },
}

/// Why a target's git over SSH would need the operator's machine, and what fixes it.
///
/// Every variant names the target (as its shell's address), the git host, and the key involved,
/// so the operator can act without reading a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetKeyRefusal {
    /// The target's ssh config names no identity file that exists there, and no agent on the
    /// target holds an identity.
    NoKey {
        target: ShellAddress,
        git_host: String,
    },
    /// `key` has a passphrase, and no ssh-agent runs on the target to hold it unlocked.
    PassphraseWithoutAgent {
        target: ShellAddress,
        git_host: String,
        key: String,
    },
    /// `key` has a passphrase, and the target's agent at `agent` does not hold it.
    NotLoaded {
        target: ShellAddress,
        git_host: String,
        key: String,
        agent: String,
    },
    /// `key` has a passphrase and no `.pub` beside it, so whether the agent at `agent` holds it
    /// cannot be told.
    NoPublicHalf {
        target: ShellAddress,
        git_host: String,
        key: String,
        agent: String,
    },
}

impl fmt::Display for TargetKeyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("#target-key 1/3: name the target, git host, key and fix")
    }
}

impl std::error::Error for TargetKeyRefusal {}

impl TargetKeyRefusal {
    /// The start's refusal: `FAILED_PRECONDITION`, carrying [`fmt::Display`]'s text.
    pub fn status(&self) -> Status {
        Status::failed_precondition(self.to_string())
    }
}

/// Why [`check_git_key_on_the_target`] admitted nothing: the key would need the operator's machine
/// ([`TargetKeyRefusal`] — what a caller that can ask for a passphrase acts on, `#target-key` 3/3),
/// or the target could not be asked at all.
#[derive(Debug)]
pub enum TargetKeyCheckFailure {
    /// The target answered, and its key cannot work on its own.
    Refused(TargetKeyRefusal),
    /// The target could not be reached, or a probe could not run: the transport's own reason.
    Unreachable(tddy_remote_shell::RemoteShellError),
}

impl fmt::Display for TargetKeyCheckFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Unreachable(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for TargetKeyCheckFailure {}

impl TargetKeyCheckFailure {
    /// The start's refusal: `FAILED_PRECONDITION` for a [`TargetKeyRefusal`], `UNAVAILABLE` with
    /// the transport's reason for an unreachable target.
    pub fn status(&self) -> Status {
        match self {
            Self::Refused(refusal) => refusal.status(),
            Self::Unreachable(error) => Status::unavailable(error.to_string()),
        }
    }
}

/// The host a git remote URL reaches over SSH: `github.com` for `git@github.com:org/repo.git`,
/// `git.example.com` for `ssh://git@git.example.com:2222/org/repo.git`. `None` for a remote that
/// is not reached over SSH (`https://`, `file://`, a local path).
pub fn git_ssh_host_of(git_url: &str) -> Option<String> {
    let _ = git_url;
    todo!("#target-key 1/3: the SSH host of a git remote URL")
}

/// Ask the target `shell` reaches whether the key its git uses for `git_url` works without the
/// operator's machine.
///
/// Whenever an agent of the target's own was found — on success, and on a
/// [`TargetKeyRefusal::NotLoaded`] refusal alike — [`tddy_remote_shell::TDDY_AGENT_LINK`] is
/// pointed at it, so a key loaded into it afterwards is found there.
///
/// A key that would need the operator's machine is [`TargetKeyCheckFailure::Refused`], typed so a
/// caller that can ask the operator for the passphrase can act on it; a target that cannot be
/// reached is [`TargetKeyCheckFailure::Unreachable`], never a key problem.
/// [`TargetKeyCheckFailure::status`] is the start's refusal.
pub async fn check_git_key_on_the_target(
    shell: &dyn RemoteShell,
    git_url: &str,
) -> Result<TargetGitKey, TargetKeyCheckFailure> {
    let _ = (shell, git_url);
    todo!("#target-key 1/3: probe the target's key and agent, judge, refresh the link")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn the_git_host_of_an_scp_like_url() {
        // When
        let host = git_ssh_host_of("git@github.com:wix-private/tddy-coder.git");

        // Then
        assert_eq!(host.as_deref(), Some("github.com"));
    }

    #[test]
    fn the_git_host_of_an_ssh_url_with_user_and_port() {
        // When
        let host = git_ssh_host_of("ssh://git@git.example.com:2222/acme/alpha.git");

        // Then the port is ssh's business, not part of the host ssh config is asked about
        assert_eq!(host.as_deref(), Some("git.example.com"));
    }

    #[test]
    fn an_https_or_local_url_has_no_ssh_host() {
        // When / Then
        assert_eq!(git_ssh_host_of("https://github.com/acme/alpha.git"), None);
        assert_eq!(git_ssh_host_of("file:///srv/git/alpha.git"), None);
        assert_eq!(git_ssh_host_of("/srv/git/alpha.git"), None);
    }

    #[test]
    fn a_refusal_without_an_agent_names_target_host_key_and_every_fix() {
        // Given
        let refusal = TargetKeyRefusal::PassphraseWithoutAgent {
            target: ShellAddress::new("coder", "ada/devbox"),
            git_host: "github.com".to_string(),
            key: "/home/coder/.ssh/id_ed25519".to_string(),
        };

        // When
        let status = refusal.status();

        // Then the operator is told where, what, and the three ways out
        assert_eq!(status.code(), tddy_rpc::Code::FailedPrecondition);
        let said = status.message();
        for named in [
            "ada/devbox",
            "github.com",
            "/home/coder/.ssh/id_ed25519",
            "ssh-agent",
            "passphrase",
            "Forward my SSH agent",
        ] {
            assert!(said.contains(named), "{named:?} is not named in: {said}");
        }
    }

    #[test]
    fn a_refusal_for_a_key_the_agent_lacks_names_ssh_add_on_the_target() {
        // Given
        let refusal = TargetKeyRefusal::NotLoaded {
            target: ShellAddress::new("ssh", "buildbox"),
            git_host: "github.com".to_string(),
            key: "/home/dev/.ssh/id_ed25519".to_string(),
            agent: "/run/user/1000/ssh-agent.socket".to_string(),
        };

        // When
        let said = refusal.to_string();

        // Then
        assert!(
            said.contains("buildbox") && said.contains("ssh-add /home/dev/.ssh/id_ed25519"),
            "{said}"
        );
    }
}
