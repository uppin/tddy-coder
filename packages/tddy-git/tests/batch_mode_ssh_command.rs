//! The `GIT_SSH_COMMAND` a daemon-run git operation runs with once its key is settled
//! (`#key-unlock` 5/7): never one that could prompt.

use tddy_git::api::batch_mode_ssh_command;

#[test]
fn with_no_configured_command_git_runs_plain_ssh_in_batch_mode() {
    assert_eq!(batch_mode_ssh_command(None), "ssh -o BatchMode=yes");
}

#[test]
fn a_configured_command_keeps_its_own_options_and_gains_batch_mode() {
    assert_eq!(
        batch_mode_ssh_command(Some("/usr/bin/ssh -o ConnectTimeout=10")),
        "/usr/bin/ssh -o ConnectTimeout=10 -o BatchMode=yes"
    );
}
