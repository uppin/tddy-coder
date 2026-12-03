//! Acceptance: a target session's git key is usable without the operator's machine, or the start is
//! told exactly why not (`#target-key` 1/3).
//!
//! The target is this machine, reached through a throwaway login: its own `HOME` and
//! `XDG_RUNTIME_DIR`, a login shell that reads no profile, real keys made by `ssh-keygen`, and a
//! real `ssh-agent` (stopped by its recorded pid). Only `ssh -G` is stood in for: OpenSSH reads
//! `~/.ssh/config` from the passwd home, not from `$HOME`, so the real one would answer with the
//! test runner's own config.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md

mod target_login_support;

use pretty_assertions::assert_eq;
use tddy_agent_launch::target_git_key::{
    check_git_key_on_the_target, TargetGitKey, TargetKeyCheckFailure, TargetKeyRefusal,
};
use tddy_remote_shell::InMemoryShell;
use tddy_rpc::Code;

use target_login_support::{a_target_login, Passphrase};

/// The project's remote, reached over SSH.
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";

#[tokio::test]
async fn a_key_without_a_passphrase_is_usable_without_the_operators_agent() {
    // Given a target whose ssh config names a key that has no passphrase, and no agent at all
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::None)
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"]);

    // When
    let key = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await;

    // Then
    assert_eq!(
        key.map_err(|failure| failure.to_string()),
        Ok(TargetGitKey::NoPassphrase {
            key: target.key_path("id_ed25519")
        })
    );
}

#[tokio::test]
async fn a_passphrase_key_already_in_the_targets_agent_is_usable() {
    // Given a target whose key has a passphrase and is already loaded into its own agent
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent()
        .whose_agent_holds("id_ed25519");

    // When
    let key = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await;

    // Then
    assert_eq!(
        key.map_err(|failure| failure.to_string()),
        Ok(TargetGitKey::InTargetAgent {
            key: target.key_path("id_ed25519"),
            agent: target.agent_socket(),
        })
    );
}

#[tokio::test]
async fn the_stable_link_points_at_the_targets_own_agent() {
    // Given a target whose key is held by its own agent
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent()
        .whose_agent_holds("id_ed25519");

    // When the start checks it
    check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE)
        .await
        .unwrap_or_else(|failure| panic!("the key is usable: {failure}"));

    // Then every command of the session finds that agent at the stable link
    assert_eq!(target.stable_link(), Some(target.agent_socket()));
}

#[tokio::test]
async fn a_passphrase_key_on_a_target_with_no_agent_is_refused_naming_target_key_and_fixes() {
    // Given a target whose only key has a passphrase, and no ssh-agent of its own
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"]);

    // When
    let refused = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE)
        .await
        .expect_err("a locked key with no agent cannot work on its own")
        .status();

    // Then the operator is told where, which key, and every way out
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    for named in [
        target.address().as_str(),
        "github.com",
        target.key_path("id_ed25519").as_str(),
        "ssh-agent",
        "passphrase",
        "Forward my SSH agent",
    ] {
        assert!(said.contains(named), "{named:?} is not named in: {said}");
    }
    assert_eq!(target.stable_link(), None);
}

#[tokio::test]
async fn a_passphrase_key_missing_from_the_targets_agent_is_refused_naming_ssh_add() {
    // Given a target whose key has a passphrase, and an agent that does not hold it
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent();

    // When
    let refused = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE)
        .await
        .expect_err("a locked key the agent lacks would need this machine")
        .status();

    // Then the fix is one command on the target
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    let ssh_add = format!("ssh-add {}", target.key_path("id_ed25519"));
    assert!(
        said.contains(target.address().as_str()) && said.contains(&ssh_add),
        "{said}"
    );
}

#[tokio::test]
async fn the_key_checked_is_the_identity_file_the_targets_ssh_config_names() {
    // Given a target holding a locked default key, whose ssh config sends github.com to another,
    // unlocked key
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .with_key("work_github", Passphrase::None)
        .whose_ssh_config_names(&["~/.ssh/work_github"]);

    // When
    let key = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await;

    // Then the key that counts is the one ssh would use, not the default
    assert_eq!(
        key.map_err(|failure| failure.to_string()),
        Ok(TargetGitKey::NoPassphrase {
            key: target.key_path("work_github")
        })
    );
}

#[tokio::test]
async fn an_identity_in_the_targets_agent_answers_when_no_identity_file_exists() {
    // Given a target with no key file at all — its agent holds the only identity
    let target = a_target_login()
        .with_key("hardware_backed", Passphrase::Is("correct horse"))
        .running_an_agent()
        .whose_agent_holds("hardware_backed")
        .without_key_files("hardware_backed")
        .whose_ssh_config_names(&["~/.ssh/id_ed25519", "~/.ssh/id_rsa"]);

    // When
    let key = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await;

    // Then ssh offers the agent's identity, so the session's git works without this machine
    assert_eq!(
        key.map_err(|failure| failure.to_string()),
        Ok(TargetGitKey::AgentIdentity {
            agent: target.agent_socket()
        })
    );
}

#[tokio::test]
async fn an_https_remote_needs_no_key_check() {
    // Given any target
    let target = InMemoryShell::new("buildbox");

    // When the project's remote is not reached over SSH
    let key = check_git_key_on_the_target(&target, "https://github.com/acme/alpha.git").await;

    // Then no key is involved, and the target is not asked anything
    assert_eq!(
        (
            key.map_err(|failure| failure.to_string()),
            target.commands_run()
        ),
        (Ok(TargetGitKey::NotOverSsh), Vec::<String>::new())
    );
}

#[tokio::test]
async fn an_unreachable_target_is_unavailable_rather_than_a_key_problem() {
    // Given a target its transport cannot reach
    let target = InMemoryShell::new("buildbox");
    target.is_unreachable("Could not resolve hostname buildbox");

    // When
    let refused = check_git_key_on_the_target(&target, PROJECT_REMOTE)
        .await
        .expect_err("an unreachable target admits nothing")
        .status();

    // Then
    assert_eq!(
        (
            refused.code(),
            refused
                .message()
                .contains("Could not resolve hostname buildbox")
        ),
        (Code::Unavailable, true)
    );
}

#[tokio::test]
async fn a_key_missing_from_the_targets_agent_is_refused_typed_and_the_link_points_at_that_agent() {
    // Given a target whose key has a passphrase, and an agent that does not hold it yet
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent();

    // When
    let failure = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE)
        .await
        .expect_err("a locked key the agent lacks would need this machine");

    // Then a caller that can ask for the passphrase learns which key and which agent — and a key
    // loaded into that agent later is found at the stable link
    let (key, agent) = match &failure {
        TargetKeyCheckFailure::Refused(TargetKeyRefusal::NotLoaded { key, agent, .. }) => {
            (key.clone(), agent.clone())
        }
        other => panic!("expected a NotLoaded refusal, got {other:?}"),
    };
    assert_eq!(
        (key, agent, target.stable_link()),
        (
            target.key_path("id_ed25519"),
            target.agent_socket(),
            Some(target.agent_socket())
        )
    );
}
