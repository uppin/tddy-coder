//! Acceptance: a session's agent runs git over SSH with a locked key, and waits for the session's
//! owner to unlock it instead of failing (`#key-unlock` 4/7).
//!
//! Real: `git`, `ssh`, a user-mode `sshd`, an `ssh-agent`, the `tddy-tools git-ssh` wrapper, the
//! toolcall socket, the session's `ssh-key` handler, the daemon's askpass endpoint and host prompt
//! registry. Scripted: the owner, who answers the way a browser does.
//!
//! Needs `sshd`, `ssh-keygen`, `ssh-agent`, and built `tddy-askpass` and `tddy-tools`.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-agent-git-key-prd.md

#[allow(dead_code)]
mod support;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use support::rig::{a_clone_rig, SESSION};
use support::sshd::an_sshd;
use tddy_agent_launch::session_ssh_key::{
    agent_git_ssh_environment, SessionSshKeyHandler, AGENT_GIT_SSH_COMMAND,
};
use tddy_core::toolcall::{
    start_toolcall_listener_with_handlers, ListenerHandlers, SshKeyHandler, SshKeyResponse,
};
use tddy_host_service::host_prompts::PromptAbout;
use tddy_host_service::host_registry::now_unix_ms;
use tddy_ssh_key::{
    AskpassOutcome, KeyOperation, OperatorPassphrase, PassphraseRequest, PromptContext,
};

const PASSPHRASE: &str = "correct horse battery staple";

#[tokio::test(flavor = "multi_thread")]
async fn an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a server that admits only a passphrase-protected key, an empty agent, an owner who
    // knows the passphrase, and the session's host answering its agent's toolcall socket
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let data = tempfile::tempdir().unwrap();
    let (socket, _requests) = start_toolcall_listener_with_handlers(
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
async fn the_owner_is_asked_for_ten_minutes_with_the_session_and_agent_git_context() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a session whose agent needs a locked key
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let handler = rig.the_sessions_ssh_key_handler();

    // When the agent's wrapper asks for it
    let asked_at = now_unix_ms();
    let answered = handler.ssh_key(rig.the_wrappers_request()).await;

    // Then ssh may run, and the owner's one prompt lived the mid-session ten minutes, about this
    // session's agent git
    assert_eq!(
        answered,
        SshKeyResponse::ready_with_agent(rig.agent.socket().display().to_string())
    );
    let raised = rig.operator.prompts_raised();
    assert_eq!(raised.len(), 1, "{raised:?}");
    let lives = raised[0].expires_at_unix_ms - asked_at;
    assert!(
        (600_000..=605_000).contains(&lives),
        "a mid-session prompt lives ten minutes, this one {lives} ms"
    );
    assert_eq!(
        raised[0].context,
        Some(PromptAbout::from(&PromptContext {
            session_id: Some(SESSION.to_string()),
            operation: KeyOperation::AgentGit,
        }))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_usable_key_goes_straight_to_ssh_without_a_prompt() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a key the session's agent already unlocked once
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let handler = rig.the_sessions_ssh_key_handler();
    handler.ssh_key(rig.the_wrappers_request()).await;

    // When the agent's git needs it again
    let answered = handler.ssh_key(rig.the_wrappers_request()).await;

    // Then ssh may run at once, and the owner was not asked a second time
    assert_eq!(
        answered,
        SshKeyResponse::ready_with_agent(rig.agent.socket().display().to_string())
    );
    assert_eq!(rig.operator.prompts_raised().len(), 1);
}

/// An owner who cancels every prompt they are shown.
struct AnOwnerWhoCancels;

#[async_trait]
impl OperatorPassphrase for AnOwnerWhoCancels {
    async fn ask(&self, _request: PassphraseRequest<'_>) -> AskpassOutcome {
        AskpassOutcome::Refused("cancelled by the operator".to_string())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_prompt_fails_the_agents_git_at_once() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given an owner who cancels the prompt
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let handler = SessionSshKeyHandler {
        asker: Arc::new(AnOwnerWhoCancels),
        ..rig.the_sessions_ssh_key_handler()
    };

    // When the agent's wrapper asks for the key
    let answered = tokio::time::timeout(
        Duration::from_secs(30),
        handler.ssh_key(rig.the_wrappers_request()),
    )
    .await
    .expect("a cancel ends the wait at once");

    // Then ssh may not run, and nothing was loaded
    assert_eq!(answered, SshKeyResponse::Cancelled);
    assert!(rig.agent.fingerprints().is_empty());
}

#[test]
fn the_local_agent_environment_routes_git_ssh_through_the_wrapper_and_carries_no_askpass() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given the environment a local session's agent runs git with
    let identity = tddy_accounts::GitIdentity {
        name: "Ada".to_string(),
        email: "ada@example.com".to_string(),
    };
    let environment = tddy_agent_launch::session_git::session_git_environment_of(&identity);

    // Then git's ssh is the wrapper, and nothing that could ask for or carry a passphrase is there
    assert_eq!(
        agent_git_ssh_environment(),
        vec![(
            "GIT_SSH_COMMAND".to_string(),
            AGENT_GIT_SSH_COMMAND.to_string()
        )]
    );
    assert!(
        environment
            .iter()
            .any(|(key, value)| key == "GIT_SSH_COMMAND" && value == AGENT_GIT_SSH_COMMAND),
        "{environment:?}"
    );
    let asking: Vec<&String> = environment
        .iter()
        .map(|(key, _)| key)
        .filter(|key| key.starts_with("SSH_ASKPASS") || key.starts_with("TDDY_ASKPASS"))
        .collect();
    assert_eq!(asking, Vec::<&String>::new());
}
