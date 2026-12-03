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

use tddy_core::ssh_exec::shell_single_quote;
use tddy_remote_shell::{ExecRequest, RemoteShell, ShellAddress, TDDY_AGENT_LINK};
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
        match self {
            Self::NoKey { target, git_host } => write!(
                f,
                "the {target}'s ssh config names no identity file that exists there and no \
                 ssh-agent on it holds an identity, so git cannot reach {git_host} on its own: \
                 give the target a key, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::PassphraseWithoutAgent {
                target,
                git_host,
                key,
            } => write!(
                f,
                "the {target}'s key {key} has a passphrase and no ssh-agent on the target holds \
                 it, so git cannot reach {git_host} on its own. Fixes: ssh-add {key} on the \
                 target, give the key no passphrase, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::NotLoaded {
                target,
                git_host,
                key,
                agent,
            } => write!(
                f,
                "the {target}'s key {key} has a passphrase and the ssh-agent at {agent} does not \
                 hold it, so git cannot reach {git_host} on its own. Fixes: ssh-add {key} on the \
                 target, or Forward my SSH agent (forward_ssh_agent)"
            ),
            Self::NoPublicHalf {
                target,
                git_host,
                key,
                agent,
            } => write!(
                f,
                "the {target}'s key {key} has a passphrase and no {key}.pub beside it, so whether \
                 the ssh-agent at {agent} holds it cannot be told; git cannot reach {git_host} on \
                 its own. Fixes: give the key its public half, or Forward my SSH agent \
                 (forward_ssh_agent)"
            ),
        }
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
    if let Some(rest) = git_url.strip_prefix("ssh://") {
        // ssh://[user@]host[:port]/path
        let authority = rest.split('/').next()?;
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let host = host.split(':').next().unwrap_or(host);
        return (!host.is_empty()).then(|| host.to_string());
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
    (!host.is_empty()).then(|| host.to_string())
}

/// How [`check_git_key_on_the_target`] reads a probe's answer.
mod probe {
    /// One identity file the target's ssh config names, as the target sees it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) enum KeyState {
        /// The private key opens without a passphrase.
        Plain(String),
        /// The private key has a passphrase; its `.pub`'s fingerprint when there is one.
        Locked {
            key: String,
            fingerprint: Option<String>,
        },
    }

    /// `check`'s stdout, run by the target's login shell: the identity files `ssh -G <host>`
    /// names, with a leading `~/` expanded to the login's `$HOME` **on the target**.
    pub(super) fn identity_files(stdout: &str) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for line in stdout.lines() {
            if line.is_empty() {
                continue;
            }
            if !files.contains(&line.to_string()) {
                files.push(line.to_string());
            }
        }
        files
    }

    /// The key-state probe's stdout: one line per identity file that exists there.
    pub(super) fn key_states(stdout: &str) -> Vec<KeyState> {
        stdout
            .lines()
            .filter_map(|line| {
                if let Some(key) = line.strip_prefix("plain ") {
                    Some(KeyState::Plain(key.to_string()))
                } else if let Some(rest) = line.strip_prefix("locked-nopub ") {
                    Some(KeyState::Locked {
                        key: rest.to_string(),
                        fingerprint: None,
                    })
                } else if let Some(rest) = line.strip_prefix("locked ") {
                    rest.rsplit_once(' ')
                        .map(|(key, fingerprint)| KeyState::Locked {
                            key: key.to_string(),
                            fingerprint: Some(fingerprint.to_string()),
                        })
                } else {
                    None
                }
            })
            .collect()
    }

    /// The agent probe's answer: the socket that answered, and the `SHA256:` fingerprints it
    /// holds.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) struct FoundAgent {
        pub(super) socket: String,
        pub(super) identities: Vec<String>,
    }

    /// The agent probe's stdout.
    pub(super) fn the_agent(stdout: &str) -> Option<FoundAgent> {
        let mut lines = stdout.lines();
        let socket = lines.next()?.strip_prefix("agent ")?;
        Some(FoundAgent {
            socket: socket.to_string(),
            identities: lines
                .filter_map(|line| line.split_whitespace().nth(1))
                .filter(|word| word.starts_with("SHA256:"))
                .map(str::to_string)
                .collect(),
        })
    }
}

use probe::{FoundAgent, KeyState};

/// `inner`, run by the target's login shell; its stdout when it exits 0. A nonzero exit — the
/// target answered, and the probe could not run — or a failed exec is [`TargetKeyCheckFailure::
/// Unreachable`]: the transport's own reason, never a key problem.
async fn run_probe(shell: &dyn RemoteShell, inner: &str) -> Result<String, TargetKeyCheckFailure> {
    let output = shell
        .exec(ExecRequest::new(
            crate::remote_agent_launch::target_login_run(inner),
        ))
        .await
        .map_err(TargetKeyCheckFailure::Unreachable)?;
    if output.status != 0 {
        return Err(TargetKeyCheckFailure::Unreachable(
            tddy_remote_shell::RemoteShellError::Exited {
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            },
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The identity files the target's own `ssh -G <git_host>` names, each `~/` expanded to the
/// login's `$HOME` on the target. A target whose `ssh -G` fails cannot be asked about its keys.
async fn identity_files_on_the_target(
    shell: &dyn RemoteShell,
    git_host: &str,
) -> Result<Vec<String>, TargetKeyCheckFailure> {
    let inner = format!(
        "out=$(ssh -G {} 2>/dev/null) || exit 1; \
         printf '%s\\n' \"$out\" | while read -r key value; do \
           if [ \"$key\" = identityfile ] && [ -n \"$value\" ]; then \
             case \"$value\" in '~'/*) value=\"$HOME/${{value#\\~/}}\" ;; esac; \
             printf '%s\\n' \"$value\"; \
           fi; \
         done",
        shell_single_quote(git_host)
    );
    run_probe(shell, &inner)
        .await
        .map(|stdout| probe::identity_files(&stdout))
}

/// Which of `files` exist on the target, and whether each opens without a passphrase; the `.pub`
/// fingerprint of a locked one, so its presence in an agent can be told.
async fn key_states_on_the_target(
    shell: &dyn RemoteShell,
    files: &[String],
) -> Result<Vec<KeyState>, TargetKeyCheckFailure> {
    let listed: String = files
        .iter()
        .map(|file| format!("{} ", shell_single_quote(file)))
        .collect();
    let inner = format!(
        "for f in {listed}; do \
           [ -f \"$f\" ] || continue; \
           if ssh-keygen -y -P '' -f \"$f\" >/dev/null 2>&1; then \
             printf 'plain %s\\n' \"$f\"; continue; \
           fi; \
           fp=$(ssh-keygen -lf \"$f.pub\" 2>/dev/null | head -n 1 | cut -d ' ' -f 2); \
           if [ -f \"$f.pub\" ] && [ -n \"$fp\" ]; then \
             printf 'locked %s %s\\n' \"$f\" \"$fp\"; \
           else \
             printf 'locked-nopub %s\\n' \"$f\"; \
           fi; \
         done"
    );
    run_probe(shell, &inner)
        .await
        .map(|stdout| probe::key_states(&stdout))
}

/// The ssh-agent that answers on the target, among the places a target's own agent lives: the
/// login's `SSH_AUTH_SOCK` first, then the runtime directory's known sockets and a hand-started
/// `~/.ssh/agent.sock`. The first `ssh-add -l` reaches (exit 0 or 1) wins; the stable link itself
/// is never a candidate, so a re-check does not mistake it for an agent.
async fn the_agent_on_the_target(
    shell: &dyn RemoteShell,
) -> Result<Option<FoundAgent>, TargetKeyCheckFailure> {
    let inner = "link=\"$HOME/.ssh/tddy-agent.sock\"; \
                 agent=''; \
                 for cand in \"$SSH_AUTH_SOCK\" \"$XDG_RUNTIME_DIR/ssh-agent.socket\" \
                              \"$XDG_RUNTIME_DIR/gcr/ssh\" \"$XDG_RUNTIME_DIR/openssh_agent\" \
                              \"$HOME/.ssh/agent.sock\"; do \
                   [ -n \"$cand\" ] || continue; \
                   [ \"$cand\" = \"$link\" ] && continue; \
                   SSH_AUTH_SOCK=\"$cand\" ssh-add -l >/dev/null 2>&1; \
                   if [ $? -le 1 ]; then agent=$cand; break; fi; \
                 done; \
                 if [ -n \"$agent\" ]; then \
                   printf 'agent %s\\n' \"$agent\"; \
                   SSH_AUTH_SOCK=\"$agent\" ssh-add -l -E sha256 2>/dev/null; \
                 else \
                   printf 'no-agent\\n'; \
                 fi; \
                 exit 0";
    run_probe(shell, inner)
        .await
        .map(|stdout| probe::the_agent(&stdout))
}

/// Point [`tddy_remote_shell::TDDY_AGENT_LINK`] at the target's agent `agent`, so every command
/// the session runs there finds that agent at one stable path whatever its real socket is.
async fn pin_the_agent(shell: &dyn RemoteShell, agent: &str) -> Result<(), TargetKeyCheckFailure> {
    let inner = format!(
        "mkdir -p \"$HOME/.ssh\" && ln -sfn {} {TDDY_AGENT_LINK}",
        shell_single_quote(agent)
    );
    run_probe(shell, &inner).await.map(|_| ())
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
    let Some(git_host) = git_ssh_host_of(git_url) else {
        return Ok(TargetGitKey::NotOverSsh);
    };
    let files = identity_files_on_the_target(shell, &git_host).await?;
    let keys = key_states_on_the_target(shell, &files).await?;
    if let Some(KeyState::Plain(key)) = keys
        .iter()
        .find(|state| matches!(state, KeyState::Plain(_)))
    {
        // A key that opens on its own needs no agent, on the target or anywhere.
        return Ok(TargetGitKey::NoPassphrase { key: key.clone() });
    }
    let agent = the_agent_on_the_target(shell).await?;
    if let Some(found) = &agent {
        // The target has an agent of its own: the session's commands find it at the stable link,
        // whether or not the key it holds is the one git uses.
        pin_the_agent(shell, &found.socket).await?;
    }
    let refused = |refusal| TargetKeyCheckFailure::Refused(refusal);
    if keys.is_empty() {
        // No identity file exists there: ssh offers the agent's identities, so the agent holding
        // at least one is the key.
        return match agent {
            Some(found) if !found.identities.is_empty() => Ok(TargetGitKey::AgentIdentity {
                agent: found.socket,
            }),
            _ => Err(refused(TargetKeyRefusal::NoKey {
                target: shell.address(),
                git_host,
            })),
        };
    }
    let Some(found) = agent else {
        let key = first_locked(&keys);
        return Err(refused(TargetKeyRefusal::PassphraseWithoutAgent {
            target: shell.address(),
            git_host,
            key,
        }));
    };
    if let Some(key) = keys
        .iter()
        .filter_map(|state| match state {
            KeyState::Locked { key, fingerprint } => {
                fingerprint.as_ref().map(|fingerprint| (key, fingerprint))
            }
            KeyState::Plain(_) => None,
        })
        .find(|(_, fingerprint)| found.identities.contains(fingerprint))
        .map(|(key, _)| key.clone())
    {
        return Ok(TargetGitKey::InTargetAgent {
            key,
            agent: found.socket,
        });
    }
    if let Some(key) = keys
        .iter()
        .filter_map(|state| match state {
            KeyState::Locked {
                key,
                fingerprint: None,
            } => Some(key.clone()),
            _ => None,
        })
        .next()
    {
        return Err(refused(TargetKeyRefusal::NoPublicHalf {
            target: shell.address(),
            git_host,
            key,
            agent: found.socket,
        }));
    }
    Err(refused(TargetKeyRefusal::NotLoaded {
        target: shell.address(),
        git_host,
        key: first_locked(&keys),
        agent: found.socket,
    }))
}

/// The first key of `keys` that has a passphrase — the one a refusal names.
fn first_locked(keys: &[KeyState]) -> String {
    keys.iter()
        .filter_map(|state| match state {
            KeyState::Locked { key, .. } => Some(key.clone()),
            KeyState::Plain(_) => None,
        })
        .next()
        .expect("a key list reaching here holds only locked keys")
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
