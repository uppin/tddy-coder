//! Check a key, ask for it when it is locked, load it, check again.

use async_trait::async_trait;
use tddy_remote_shell_api::api::RemoteShell;

use crate::api::{
    AskpassOutcome, GitKey, KeyLoading, KeyPrompting, KeyRefusal, KeySettler, KeySite,
    OperatorPassphrase, PassphraseRequest, PromptContext, PromptWait, SshDestination,
    MAX_PASSPHRASE_TRIES,
};
use crate::key_settle::{load_the_key, AskpassHelper, KeyAddFailure};
use crate::target_git_key::{check_the_key, start_the_target_agent};

/// The [`KeySettler`] a daemon is given: [`settle_key_for_ssh_host`] behind the port.
pub struct SshKeyLoader;

#[async_trait]
impl KeySettler for SshKeyLoader {
    async fn settle_key(
        &self,
        shell: &dyn RemoteShell,
        destination: &SshDestination,
        prompting: KeyPrompting<'_>,
        loading: &KeyLoading,
    ) -> Result<GitKey, KeyRefusal> {
        settle_key_for_ssh_host(shell, destination, prompting, loading).await
    }
}

/// Make the key ssh would use for `destination` usable on the machine `shell` reaches, without
/// any ssh process ever being given a passphrase:
/// 1. `ssh -G <options> <host>` names the identity files; each is checked (`ssh-keygen -y -P ''`,
///    then the agent's fingerprints);
/// 2. a key that opens on its own, or is already in the agent, is the answer — nobody is asked;
/// 3. a key missing from the agent ([`KeyRefusal::NotLoaded`]) — or a target with no agent at all,
///    where one is started first — is asked for when `prompting` allows it, and loaded with `ssh-add -t <loading.lifetime>`, the passphrase on the helper's
///    stdin only — a wrong one is asked for again, up to [`MAX_PASSPHRASE_TRIES`];
/// 4. the key is checked again.
///
/// A shell that forwards the operator's agent is never checked (#1102). Every refusal names the
/// machine, the host, the key and the fix.
pub async fn settle_key_for_ssh_host(
    shell: &dyn RemoteShell,
    destination: &SshDestination,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<GitKey, KeyRefusal> {
    if shell.agent_forwarding().is_on() {
        // The session chose to depend on the machine it starts from: nothing runs there.
        return Ok(GitKey::ForwardedAgent);
    }
    match check_the_key(shell, destination, &loading.site).await {
        Ok(key) => Ok(key),
        Err(refusal) => match prompting {
            KeyPrompting::FailFast => Err(refusal),
            KeyPrompting::AskOperator {
                operator,
                asker,
                wait,
                context,
            } => {
                let refusal =
                    match start_an_agent_to_load_into(shell, refusal, loading, destination).await {
                        Started::Checked(checked) => match checked {
                            Ok(key) => return Ok(key),
                            Err(refusal) => refusal,
                        },
                        Started::NotNeeded(refusal) => refusal,
                        Started::Failed(refusal) => return Err(refusal),
                    };
                ask_and_load(
                    shell,
                    destination,
                    refusal,
                    operator,
                    asker,
                    wait,
                    &context,
                    loading,
                )
                .await
            }
        },
    }
}

/// What starting an agent on a target came to.
enum Started {
    /// The refusal was not "no agent on the target": nothing was started.
    NotNeeded(KeyRefusal),
    /// An agent was started and the key checked again.
    Checked(Result<GitKey, KeyRefusal>),
    /// The agent could not be started: why.
    Failed(KeyRefusal),
}

/// A locked key on a target with no ssh-agent has nowhere to be loaded, but the operator can be
/// asked for its passphrase: start an agent on the target (`~/.ssh/agent.sock`) and check the key
/// again, so it is [`KeyRefusal::NotLoaded`] into an agent that exists. Only an asking settle gets
/// here — failing fast starts nothing.
async fn start_an_agent_to_load_into(
    shell: &dyn RemoteShell,
    refusal: KeyRefusal,
    loading: &KeyLoading,
    destination: &SshDestination,
) -> Started {
    let KeyRefusal::PassphraseWithoutAgent { shell: address, .. } = &refusal else {
        return Started::NotNeeded(refusal);
    };
    if !matches!(loading.site, KeySite::Target) {
        return Started::NotNeeded(refusal);
    }
    let address = address.clone();
    match start_the_target_agent(shell).await {
        Ok(()) => Started::Checked(check_the_key(shell, destination, &loading.site).await),
        Err(error) => Started::Failed(KeyRefusal::Unreachable {
            shell: address,
            reason: format!("no ssh-agent runs there and one could not be started: {error}"),
        }),
    }
}

/// Answer a [`KeyRefusal::NotLoaded`] check with the operator: ask for the key's passphrase and
/// load it, up to [`MAX_PASSPHRASE_TRIES`] times, then check again. Every other refusal is the
/// answer as it is — a key with no agent on the machine has nowhere to be loaded.
#[allow(clippy::too_many_arguments)] // The prompting's four parts and the check's two; a struct would name what the caller already named.
async fn ask_and_load(
    shell: &dyn RemoteShell,
    destination: &SshDestination,
    refusal: KeyRefusal,
    operator: &str,
    asker: &dyn OperatorPassphrase,
    wait: PromptWait,
    context: &PromptContext,
    loading: &KeyLoading,
) -> Result<GitKey, KeyRefusal> {
    let KeyRefusal::NotLoaded {
        shell: address,
        ssh_host,
        key,
        agent,
    } = refusal
    else {
        return Err(refusal);
    };
    let (helper, target_agent) = match &loading.site {
        KeySite::Target => (AskpassHelper::WrittenToTheLogin, Some(agent.as_str())),
        // The daemon host loads through the shell's own agent and the installed stdin relay;
        // nothing is written into the user's home.
        KeySite::DaemonHost { askpass } => (AskpassHelper::At(askpass), None),
    };
    let subject = format!("{key} on {address}");
    let mut asked_about = subject.clone();
    for _ in 0..MAX_PASSPHRASE_TRIES {
        match asker
            .ask(PassphraseRequest {
                operator,
                subject: &asked_about,
                wait,
                context,
            })
            .await
        {
            AskpassOutcome::Answer(passphrase) => {
                let loaded = load_the_key(
                    shell,
                    &key,
                    target_agent,
                    helper,
                    loading.lifetime.as_ssh_add_seconds(),
                    &passphrase,
                )
                .await;
                match loaded {
                    Ok(()) => {
                        // Loaded into the agent: the check is the answer now.
                        return check_the_key(shell, destination, &loading.site).await;
                    }
                    Err(KeyAddFailure::WrongPassphrase) => {
                        asked_about =
                            format!("{subject} (the previous passphrase did not unlock it)");
                    }
                    Err(KeyAddFailure::Failed(why)) => {
                        return Err(KeyRefusal::LoadFailed {
                            shell: address,
                            ssh_host,
                            key,
                            agent,
                            why,
                        });
                    }
                }
            }
            AskpassOutcome::Expired => {
                return Err(KeyRefusal::Unanswered {
                    shell: address,
                    ssh_host,
                    key,
                });
            }
            AskpassOutcome::Refused(reason) => {
                return Err(KeyRefusal::NotAnswered {
                    shell: address,
                    ssh_host,
                    key,
                    reason,
                });
            }
        }
    }
    Err(KeyRefusal::WrongPassphrases {
        shell: address,
        ssh_host,
        key,
    })
}

/// [`settle_key_for_ssh_host`] for the host `git_url` reaches over SSH, with no ssh options;
/// [`GitKey::NotOverSsh`] for a remote that is not reached over SSH.
pub async fn settle_git_key(
    shell: &dyn RemoteShell,
    git_url: &str,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<GitKey, KeyRefusal> {
    match SshDestination::of_git_url(git_url) {
        Some(destination) => settle_key_for_ssh_host(shell, &destination, prompting, loading).await,
        None => Ok(GitKey::NotOverSsh),
    }
}
