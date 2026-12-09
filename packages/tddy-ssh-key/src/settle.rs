//! Check a key, ask for it when it is locked, load it, check again.

use tddy_remote_shell::RemoteShell;

use crate::key::{GitKey, KeyLoading, KeyRefusal, SshDestination};
use crate::prompt::KeyPrompting;

/// How many passphrases the operator is asked for before the key is refused.
pub const MAX_PASSPHRASE_TRIES: usize = 3;

/// Make the key ssh would use for `destination` usable on the machine `shell` reaches, without
/// any ssh process ever being given a passphrase:
/// 1. `ssh -G <options> <host>` names the identity files; each is checked (`ssh-keygen -y -P ''`,
///    then the agent's fingerprints);
/// 2. a key that opens on its own, or is already in the agent, is the answer — nobody is asked;
/// 3. a key missing from the agent ([`KeyRefusal::NotLoaded`]) is asked for when `prompting`
///    allows it, and loaded with `ssh-add -t <loading.lifetime>`, the passphrase on the helper's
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
    // TODO(agent-key-loader): implement — generalised from
    // `target_key_passphrase::settle_the_git_key_on_the_target`.
    let _ = (shell, destination, prompting, loading);
    todo!("agent-key-loader: settle_key_for_ssh_host")
}

/// [`settle_key_for_ssh_host`] for the host `git_url` reaches over SSH, with no ssh options;
/// [`GitKey::NotOverSsh`] for a remote that is not reached over SSH.
pub async fn settle_git_key(
    shell: &dyn RemoteShell,
    git_url: &str,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<GitKey, KeyRefusal> {
    // TODO(agent-key-loader): implement
    let _ = (shell, git_url, prompting, loading);
    todo!("agent-key-loader: settle_git_key")
}
