//! Acceptance: a clone runs in batch mode through the OS user's agent, its key settled first.
//!
//! Runs real `git`, `ssh`, a user-mode `sshd` on a loopback port and a real `ssh-agent`: the
//! behaviours under test are ssh's own — how it refuses a host key it was told not to ask about,
//! when it gives up on a silent host, what a rejected key fails with — and a fake `ssh` would only
//! encode our assumptions about them. Only the operator is scripted, answering the way the browser
//! does (RSA-OAEP under the host's published key).
//!
//! Needs `sshd`, `ssh-keygen`, `ssh-agent` and a built `tddy-askpass`; `./test` provides them.
//!
//! Feature: docs/ft/daemon/clone-ssh-passphrase.md

mod support;

use std::path::PathBuf;
use std::time::Duration;

use support::rig::a_clone_rig;
use support::sshd::an_sshd;
use tddy_agent_launch::clone_ssh_env::{agent_socket_for, CloneAgentError};
use tddy_host_service::ssh_agent::AgentSocketResolver;

const PASSPHRASE: &str = "correct horse battery staple";

// -- everything else fails fast ----------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_host_key_confirmation_request_is_refused_and_the_clone_fails_in_seconds() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a server whose host key the client has never seen, and is told to ask about
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .unknown_to_the_client()
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;

    // When the repository is cloned
    let run = rig.clone_the_repository("first").await;

    // Then ssh's question about the host key was refused rather than put to the operator
    assert!(
        run.failure().contains("Host key verification failed"),
        "{}",
        run.failure()
    );
    assert!(
        rig.operator.prompts_raised().is_empty(),
        "a host-key question must not become a passphrase prompt"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreachable_host_fails_within_the_connect_timeout() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a server that accepts connections and never speaks SSH, and a 2 s connect timeout
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a silent listener");
    let port = silent.local_addr().expect("its address").port();
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE)
        .await
        .with_a_connect_timeout_of(Duration::from_secs(2));

    // When the repository is cloned from it
    let started = std::time::Instant::now();
    let run = rig
        .clone_from(&format!("ssh://ada@127.0.0.1:{port}/served.git"), "first")
        .await;

    // Then the clone gave up by itself, naming the timeout
    assert!(run.failure().contains("timed out"), "{}", run.failure());
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "gave up after {:?}, which is the old hang, not a connect timeout",
        started.elapsed()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_with_no_passphrase_that_the_server_rejects_fails_with_permission_denied() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a client key the server does not authorize, and no passphrase to ask for
    let sshd = an_sshd().rejecting_the_clients_unprotected_key().started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;

    // When the repository is cloned
    let run = rig.clone_the_repository("first").await;

    // Then it fails as ssh fails, and nobody was asked anything
    assert!(
        run.failure().contains("Permission denied (publickey)"),
        "{}",
        run.failure()
    );
    assert!(rig.operator.prompts_raised().is_empty());
}

// -- the agent ---------------------------------------------------------------------------------

/// A resolver that looked and found no agent for anyone.
struct NoAgentAnywhere;

impl AgentSocketResolver for NoAgentAnywhere {
    fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

#[test]
fn the_agent_lookup_names_the_os_user_when_it_finds_no_agent() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given an OS user with no ssh-agent anywhere the daemon can find

    // When the clone asks where the agent is — the planner then runs it without prompting
    // (see `clone_planner`'s tests); what it must not do is pass ssh an empty socket path
    let error = agent_socket_for(&NoAgentAnywhere, "ada").expect_err("there is nothing to name");

    // Then it is told so, by name — not handed an empty socket path for ssh to fail on later
    assert_eq!(
        error,
        CloneAgentError::NoAgentReachable {
            os_user: "ada".to_string()
        }
    );
    assert_eq!(error.to_string(), "no ssh-agent is reachable for ada");
}

// -- the key loader (`#key-unlock` 1/7): the key is settled before the clone ------------------
//
// The start clone stops handing ssh a passphrase. Its key is checked first, as the OS user; a
// locked key missing from the agent is asked for once and loaded with `ssh-add -t`, the passphrase
// on the installed `tddy-askpass`'s stdin only; then git runs with `BatchMode=yes`.

#[tokio::test(flavor = "multi_thread")]
async fn a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode()
{
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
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

#[tokio::test(flavor = "multi_thread")]
async fn a_key_already_in_the_agent_is_cloned_without_asking() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a first start that left the key in the agent
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    rig.settle_then_clone("first").await;

    // When a second start clones the same repository
    let second = rig.settle_then_clone("second").await;

    // Then it clones, and the operator was not asked a second time
    assert!(second.is_checked_out_at(&rig.sshd.repo_head()));
    assert_eq!(rig.operator.prompts_raised().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_passphrase_is_asked_again_and_the_third_fails_the_start_naming_the_key() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given an operator who always types the wrong passphrase
    const WRONG: &str = "definitely not the passphrase";
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, WRONG).await;

    // When the start settles the key
    let start = rig.settle_then_clone("wrong").await;

    // Then the operator was asked three times, no clone ran, and the refusal names the key without
    // repeating what was typed
    assert_eq!(
        rig.operator.prompts_raised().len(),
        tddy_ssh_key::MAX_PASSPHRASE_TRIES
    );
    let refusal = start.refusal();
    assert!(
        matches!(refusal, tddy_ssh_key::KeyRefusal::WrongPassphrases { .. }),
        "{refusal:?}"
    );
    let said = refusal.to_string();
    assert!(said.contains(rig.sshd.key_file_name()), "{said}");
    assert!(!said.contains(WRONG), "{said}");
    assert!(start.run.is_none(), "no clone runs on a refused key");
    assert!(rig.agent.fingerprints().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_reachable_agent_fails_the_clone_without_asking() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a user whose agent socket answers nobody
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let nowhere = tempfile::tempdir().expect("a directory with no agent in it");

    // When the start settles the key through it
    let start = rig
        .settle_then_clone_through(&nowhere.path().join("agent.sock"), "no-agent")
        .await;

    // Then nobody was asked — there is nowhere to load the key — and the refusal says so
    assert_eq!(rig.operator.prompts_raised().len(), 0);
    let refusal = start.refusal();
    assert!(
        matches!(
            refusal,
            tddy_ssh_key::KeyRefusal::PassphraseWithoutAgent { .. }
        ),
        "{refusal:?}"
    );
}
