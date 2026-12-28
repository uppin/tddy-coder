//! Whether the key ssh would use on a machine works without the operator's machine, and the
//! probes that answer it.
//!
//! A session on a target (an SSH alias, a Coder workspace) usually runs its agent in tmux, which
//! outlives every connection to it. A forwarded agent does not: it is removed with the connection.
//! So before a start or a resume, the target is asked whether the key git will use there works on
//! its own. Either:
//! - it has no passphrase, or
//! - it is already in an ssh-agent that lives on the target.
//!
//! What "the key" is comes from the machine's own ssh config: `ssh -G <options> <host>` names the
//! identity files ssh would try. "The target's agent" is whatever answers there:
//! - the login's own `SSH_AUTH_SOCK` (nothing is forwarded by default);
//! - `$XDG_RUNTIME_DIR/ssh-agent.socket`;
//! - `$XDG_RUNTIME_DIR/gcr/ssh`;
//! - `$XDG_RUNTIME_DIR/openssh_agent`;
//! - `$HOME/.ssh/agent.sock`.
//!
//! The first one `ssh-add -l` reaches is used, and the check points
//! [`tddy_remote_shell_api::api::TDDY_AGENT_LINK`] at it, so every command the session runs there finds it
//! at one stable path.
//!
//! The check itself starts no agent, loads no key and asks for no passphrase. A key that cannot
//! work on its own is refused ([`KeyRefusal`]), naming the machine, the git host, the key and the
//! fix. The one thing in this module that changes the machine is [`start_the_target_agent`]: when
//! the operator can be asked for the passphrase and the target runs no agent to load the key into,
//! tddy starts one at `~/.ssh/agent.sock` and the key is checked again.
//!
//! The probes below are the `#key-unlock` check ([`check_the_key`], the half of
//! [`crate::settle_key_for_ssh_host`](crate::settle::settle_key_for_ssh_host) that asks nobody).

use tddy_remote_shell_api::api::{ExecRequest, RemoteShell, RemoteShellError, TDDY_AGENT_LINK};
use tddy_ssh_key_login_run::shell_single_quote;

use crate::api::{GitKey, KeyRefusal, KeySite, SshDestination};

// ---------------------------------------------------------------------------
// The probes
// ---------------------------------------------------------------------------

// [`check_the_key`] is the half of `crate::settle::settle_key_for_ssh_host` that asks nobody.

/// `inner`, run by the machine's login shell; its stdout when it exits 0. A nonzero exit — the
/// machine answered, and the probe could not run — or a failed exec is the transport's own
/// failure, never a key problem.
pub(crate) async fn run_probe_raw(
    shell: &dyn RemoteShell,
    inner: &str,
) -> Result<String, RemoteShellError> {
    let output = shell
        .exec(ExecRequest::new(crate::login_run::target_login_run(inner)))
        .await?;
    if output.status != 0 {
        return Err(RemoteShellError::Exited {
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// How [`check_the_key`] reads a probe's answer.
pub(crate) mod probe {
    /// One identity file the machine's ssh config names, as the machine sees it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum KeyState {
        /// The private key opens without a passphrase.
        Plain(String),
        /// The private key has a passphrase; its `.pub`'s fingerprint when there is one.
        Locked {
            key: String,
            fingerprint: Option<String>,
        },
    }

    /// `check`'s stdout, run by the login shell: the identity files `ssh -G <host>` names, with a
    /// leading `~/` expanded to the login's `$HOME` **on the machine**.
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
    pub(crate) struct FoundAgent {
        pub(crate) socket: String,
        pub(crate) identities: Vec<String>,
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

/// The identity files the machine's own `ssh -G <options> <host>` names, each `~/` expanded to
/// the login's `$HOME` there. A machine whose `ssh -G` fails cannot be asked about its keys.
pub(crate) async fn identity_files_on_the_machine(
    shell: &dyn RemoteShell,
    destination: &SshDestination,
) -> Result<Vec<String>, RemoteShellError> {
    let options = destination
        .options
        .iter()
        .map(|option| format!("{} ", shell_single_quote(option)))
        .collect::<String>();
    let inner = format!(
        "out=$(ssh -G {options}{host} 2>/dev/null) || exit 1; \
         printf '%s\\n' \"$out\" | while read -r key value; do \
           if [ \"$key\" = identityfile ] && [ -n \"$value\" ]; then \
             case \"$value\" in '~'/*) value=\"$HOME/${{value#\\~/}}\" ;; esac; \
             printf '%s\\n' \"$value\"; \
           fi; \
         done",
        host = shell_single_quote(&destination.host)
    );
    run_probe_raw(shell, &inner)
        .await
        .map(|stdout| probe::identity_files(&stdout))
}

/// Which of `files` exist on the machine, and whether each opens without a passphrase; the `.pub`
/// fingerprint of a locked one, so its presence in an agent can be told.
pub(crate) async fn key_states_on_the_machine(
    shell: &dyn RemoteShell,
    files: &[String],
) -> Result<Vec<KeyState>, RemoteShellError> {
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
    run_probe_raw(shell, &inner)
        .await
        .map(|stdout| probe::key_states(&stdout))
}

/// The ssh-agent probe of a target: the places a target's own agent lives, the login's
/// `SSH_AUTH_SOCK` first, then the runtime directory's known sockets and a hand-started
/// `~/.ssh/agent.sock`. The first `ssh-add -l` reaches (exit 0 or 1) wins; the stable link itself
/// is never a candidate, so a re-check does not mistake it for an agent.
const THE_TARGET_AGENT_PROBE: &str = "link=\"$HOME/.ssh/tddy-agent.sock\"; \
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

/// The ssh-agent that answers on the target, among the candidate sockets above.
pub(crate) async fn the_target_agent(
    shell: &dyn RemoteShell,
) -> Result<Option<FoundAgent>, RemoteShellError> {
    run_probe_raw(shell, THE_TARGET_AGENT_PROBE)
        .await
        .map(|stdout| probe::the_agent(&stdout))
}

/// The agent the shell's commands already see — the daemon host's case: `ssh-add` against the
/// `SSH_AUTH_SOCK` the shell's environment carries, and nothing else. No well-known socket is
/// probed, and nothing is written into the user's home.
pub(crate) async fn the_given_agent(
    shell: &dyn RemoteShell,
) -> Result<Option<FoundAgent>, RemoteShellError> {
    let inner = "out=$(ssh-add -l -E sha256 2>/dev/null); rc=$?; \
                 if [ \"$rc\" -le 1 ]; then \
                   printf 'agent %s\\n' \"${SSH_AUTH_SOCK-}\"; \
                   printf '%s\\n' \"$out\"; \
                 else \
                   printf 'no-agent\\n'; \
                 fi; \
                 exit 0";
    run_probe_raw(shell, inner)
        .await
        .map(|stdout| probe::the_agent(&stdout))
}

/// Point [`tddy_remote_shell_api::api::TDDY_AGENT_LINK`] at the target's agent `agent`, so every command
/// the session runs there finds that agent at one stable path whatever its real socket is.
pub(crate) async fn pin_the_target_agent(
    shell: &dyn RemoteShell,
    agent: &str,
) -> Result<(), RemoteShellError> {
    let inner = format!(
        "mkdir -p \"$HOME/.ssh\" && ln -sfn {} {TDDY_AGENT_LINK}",
        shell_single_quote(agent)
    );
    run_probe_raw(shell, &inner).await.map(|_| ())
}

/// Start an ssh-agent on the target at `$HOME/.ssh/agent.sock` — a socket the agent probe already
/// looks for — and record its pid in `$HOME/.ssh/tddy-agent.pid`. A socket file left there by an
/// agent that is gone (nothing answers on it) is removed first, since `ssh-agent -a` refuses an
/// existing path.
pub(crate) async fn start_the_target_agent(
    shell: &dyn RemoteShell,
) -> Result<(), RemoteShellError> {
    const START: &str = "sock=\"$HOME/.ssh/agent.sock\"; \
                 mkdir -p \"$HOME/.ssh\" || exit 1; \
                 if [ -e \"$sock\" ]; then \
                   SSH_AUTH_SOCK=\"$sock\" ssh-add -l >/dev/null 2>&1; \
                   [ $? -le 1 ] && exit 0; \
                   rm -f \"$sock\" || exit 1; \
                 fi; \
                 out=$(ssh-agent -s -a \"$sock\") || exit 1; \
                 pid=$(printf '%s\\n' \"$out\" | sed -n 's/.*SSH_AGENT_PID=\\([0-9][0-9]*\\).*/\\1/p'); \
                 [ -n \"$pid\" ] || exit 1; \
                 printf '%s\\n' \"$pid\" > \"$HOME/.ssh/tddy-agent.pid\"";
    run_probe_raw(shell, START).await.map(|_| ())
}

// ---------------------------------------------------------------------------
// The check (`#key-unlock` 1/7)
// ---------------------------------------------------------------------------

/// Which key ssh would use for `destination` on the machine `shell` reaches, and whether it is
/// usable without asking anyone: [`GitKey`] when it is, [`KeyRefusal`] when it is not — including
/// [`KeyRefusal::Unreachable`] for a machine that could not be probed at all, never a key problem.
///
/// A machine whose shell forwards the operator's agent is not decided here:
/// [`crate::settle::settle_key_for_ssh_host`] returns before any probe for one.
pub(crate) async fn check_the_key(
    shell: &dyn RemoteShell,
    destination: &SshDestination,
    site: &KeySite,
) -> Result<GitKey, KeyRefusal> {
    let address = shell.address();
    let ssh_host = destination.host.clone();
    let unreachable = |error: RemoteShellError| KeyRefusal::Unreachable {
        shell: address.clone(),
        reason: error.to_string(),
    };
    let files = identity_files_on_the_machine(shell, destination)
        .await
        .map_err(unreachable)?;
    let keys = key_states_on_the_machine(shell, &files)
        .await
        .map_err(unreachable)?;
    if let Some(KeyState::Plain(key)) = keys
        .iter()
        .find(|state| matches!(state, KeyState::Plain(_)))
    {
        // A key that opens on its own needs no agent, on the target or anywhere.
        return Ok(GitKey::NoPassphrase { key: key.clone() });
    }
    let agent = match site {
        KeySite::Target => the_target_agent(shell).await.map_err(unreachable)?,
        KeySite::DaemonHost { .. } => the_given_agent(shell).await.map_err(unreachable)?,
    };
    if matches!(site, KeySite::Target) {
        if let Some(found) = &agent {
            // The target has an agent of its own: the session's commands find it at the stable
            // link, whether or not the key it holds is the one git uses.
            pin_the_target_agent(shell, &found.socket)
                .await
                .map_err(unreachable)?;
        }
    }
    if keys.is_empty() {
        // No identity file exists there: ssh offers the agent's identities, so the agent holding
        // at least one is the key.
        return match agent {
            Some(found) if !found.identities.is_empty() => Ok(GitKey::AgentIdentity {
                agent: found.socket,
            }),
            _ => Err(KeyRefusal::NoKey {
                shell: address,
                ssh_host,
            }),
        };
    }
    let Some(found) = agent else {
        let key = first_locked(&keys);
        return Err(KeyRefusal::PassphraseWithoutAgent {
            shell: address,
            ssh_host,
            key,
        });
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
        return Ok(GitKey::InAgent {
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
        return Err(KeyRefusal::NoPublicHalf {
            shell: address,
            ssh_host,
            key,
            agent: found.socket,
        });
    }
    Err(KeyRefusal::NotLoaded {
        shell: address,
        ssh_host,
        key: first_locked(&keys),
        agent: found.socket,
    })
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
