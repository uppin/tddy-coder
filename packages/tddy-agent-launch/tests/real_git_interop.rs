//! The real-git interop set of `tddy-agent-launch` (`#bazel-rust-2` 16/19): the two tests in which a
//! real `git` clones over our ssh environment from a user-mode `sshd`, the key settled first. They
//! are the only proof that the environment we hand git (the `tddy-tools git-ssh` wrapper for an
//! agent, `BatchMode=yes` through the OS user's agent for a start clone) carries a genuine pack
//! transfer end to end; every other ssh test here runs the stub, or ssh alone.
//!
//! Non-hermetic: needs the host `git`, `sshd`, `ssh-keygen`, `ssh-agent`, and built `tddy-askpass`
//! and `tddy-tools`. `tddy_workspace_bins::git_stub::REAL_GIT_INTEROP_TESTS` lists them, and the
//! marker guard in `tddy-testing-commons` holds the list to these call sites.
//!
//! PRDs: docs/dev/1-WIP/2026-12-09-key-unlock-agent-git-key-prd.md (the agent's git),
//! docs/ft/daemon/clone-ssh-passphrase.md (the start clone).

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use support::rig::a_clone_rig;
use support::sshd::an_sshd;
use tddy_core::toolcall::{start_toolcall_listener_with_handlers, ListenerHandlers};

const PASSPHRASE: &str = "correct horse battery staple";

#[tokio::test(flavor = "multi_thread")]
async fn an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio_testing::framing());
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes",
    );
    // Given a server that admits only a passphrase-protected key, an empty agent, an owner who
    // knows the passphrase, and the session's host answering its agent's toolcall socket
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let data = tempfile::tempdir().unwrap();
    let (socket, _requests) = start_toolcall_listener_with_handlers(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        None,
        None,
        data.path().to_path_buf(),
        ListenerHandlers {
            ssh_key: Some(Arc::new(rig.the_sessions_ssh_key_handler())),
            ..ListenerHandlers::default()
        },
    )
    .expect("the session's toolcall socket");

    // When the agent clones over SSH, its git running ssh through the wrapper
    let run = rig.clone_as_the_agent_through(&socket, "agent").await;

    // Then the owner was asked once, the key is in the user's agent, and git completed
    assert!(
        run.is_checked_out_at(&rig.sshd.repo_head()),
        "the agent's git did not complete: {:?}",
        run.outcome
    );
    assert_eq!(rig.operator.prompts_raised().len(), 1);
    assert_eq!(rig.agent.fingerprints(), vec![rig.sshd.key_fingerprint()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode()
{
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio_testing::framing());
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode",
    );
    // Given a server that only admits a passphrase-protected key, an empty agent, and an operator
    // who knows the passphrase
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;

    // When the start settles the key and clones
    let start = rig.settle_then_clone("settled").await;

    // Then the operator was asked once, the agent holds exactly that key, and the clone is the
    // served repository at its head
    assert!(
        matches!(start.settled, Ok(tddy_ssh_key::GitKey::InAgent { .. })),
        "{:?}",
        start.settled
    );
    assert_eq!(rig.operator.prompts_raised().len(), 1);
    assert_eq!(rig.agent.fingerprints(), vec![rig.sshd.key_fingerprint()]);
    assert!(start.is_checked_out_at(&rig.sshd.repo_head()));
}
