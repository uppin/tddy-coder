//! The key the daemon host dials a plain-ssh target with, settled before the first dial
//! (`#key-unlock` 6/7).
//!
//! `SshShell` dials `ssh -o BatchMode=yes <alias>`, so a connection key that is locked and missing
//! from the daemon host's agent fails every start, resume and reconnect with
//! `Permission denied (publickey)` — before the target's own git key is ever looked at. Here the
//! key ssh would use for the alias is settled **on the daemon host**, as the session's OS user, the
//! same way n1 settles a clone's key: checked with `ssh -G <the shell's options> <alias>`, asked
//! for when it is locked and the prompting allows it (context `TargetConnection`), loaded for the
//! configured lifetime. Then the shell dials, still in batch mode.
//!
//! Only plain-ssh targets: a Coder workspace authenticates through `coder`, and the caller never
//! hands one here.

use tddy_remote_shell::{RemoteShell, SshShell};
use tddy_rpc::Status;
use tddy_ssh_key_api::api::{KeyLoading, KeyPrompting, KeySettler, SshDestination};

/// Where `target` dials, as the key check must see it: its alias, with the connection options
/// every `SshShell` dials with (`SshShell::ssh_options`).
#[must_use]
pub fn connection_destination(target: &SshShell) -> SshDestination {
    SshDestination::to(target.alias()).with_options(SshShell::ssh_options())
}

/// Make the key `target` dials with usable on the daemon host `host_shell` reaches (the session's
/// OS user). `Ok` once ssh to the alias can authenticate without asking; otherwise the key's
/// refusal as the start's status — `FAILED_PRECONDITION` naming the key, the alias and
/// what to do, `UNAVAILABLE` for a host the settle could not reach.
pub async fn settle_the_connection_key(
    settler: &dyn KeySettler,
    host_shell: &dyn RemoteShell,
    target: &SshShell,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<(), Status> {
    settler
        .settle_key(
            host_shell,
            &connection_destination(target),
            prompting,
            loading,
        )
        .await
        .map(|_| ())
        .map_err(|refusal| refusal.status())
}
