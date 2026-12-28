//! Acceptance: a target session's git key is usable without the operator's machine, or the start
//! is told exactly why not (`#target-key` 1/3, through the `#key-unlock` loader).
//!
//! The target is this machine, reached through a throwaway login: its own `HOME` and
//! `XDG_RUNTIME_DIR`, a login shell that reads no profile, real keys made by `ssh-keygen`, and a
//! real `ssh-agent` (stopped by its recorded pid). Only `ssh -G` is stood in for: OpenSSH reads
//! `~/.ssh/config` from the passwd home, not from `$HOME`, so the real one would answer with the
//! test runner's own config.
//!
//! Every check here fails fast: nobody can be asked, so the loader's refusal *is* the check's
//! answer.
//!
//! PRD: docs/ft/daemon/target-session-ssh-key.md

mod target_login_support;

use pretty_assertions::assert_eq;
use tddy_remote_shell_testing::InMemoryShell;
use tddy_rpc::Code;
use tddy_ssh_key::{settle_git_key, GitKey, KeyLoading, KeyPrompting, KeyRefusal, KeySite};

use target_login_support::{a_target_login, Passphrase};

/// The project's remote, reached over SSH.
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";

/// Settling the project's key on a target, with nobody to ask: the refusal is the check's answer.
fn checking_fail_fast() -> (KeyPrompting<'static>, KeyLoading) {
    (
        KeyPrompting::FailFast,
        KeyLoading {
            lifetime: tddy_ssh_key::KeyLifetime::default(),
            site: KeySite::Target,
        },
    )
}

#[tokio::test]
async fn a_key_without_a_passphrase_is_usable_without_the_operators_agent() {
    // Given a target whose ssh config names a key that has no passphrase, and no agent at all
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::None)
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"]);
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let key = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading).await;

    // Then it is usable as it is
    assert_eq!(
        key.map_err(|refusal| refusal.to_string()),
        Ok(GitKey::NoPassphrase {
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
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let key = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading).await;

    // Then the target's own agent holds it
    assert_eq!(
        key.map_err(|refusal| refusal.to_string()),
        Ok(GitKey::InAgent {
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
    let (prompting, loading) = checking_fail_fast();

    // When the start checks it
    settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading)
        .await
        .unwrap_or_else(|refusal| panic!("the key is usable: {refusal}"));

    // Then every command of the session finds that agent at the stable link
    assert_eq!(target.stable_link(), Some(target.agent_socket()));
}

#[tokio::test]
async fn a_passphrase_key_on_a_target_with_no_agent_is_refused_naming_target_key_and_fixes() {
    // Given a target whose only key has a passphrase, and no ssh-agent of its own
    let target = a_target_login()
        .with_key("id_ed25519", Passphrase::Is("correct horse"))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"]);
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let refused = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading)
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
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let refused = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading)
        .await
        .expect_err("a locked key the agent lacks would need this machine")
        .status();

    // Then the refusal names the target and the key, and never a manual `ssh-add` (n125)
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    assert!(
        said.contains(target.address().as_str())
            && said.contains(&target.key_path("id_ed25519"))
            && !said.contains("ssh-add"),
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
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let key = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading).await;

    // Then the key that counts is the one ssh would use, not the default
    assert_eq!(
        key.map_err(|refusal| refusal.to_string()),
        Ok(GitKey::NoPassphrase {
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
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let key = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading).await;

    // Then ssh offers the agent's identity, so the session's git works without this machine
    assert_eq!(
        key.map_err(|refusal| refusal.to_string()),
        Ok(GitKey::AgentIdentity {
            agent: target.agent_socket()
        })
    );
}

#[tokio::test]
async fn an_https_remote_needs_no_key_check() {
    // Given any target
    let target = InMemoryShell::new("buildbox");
    let (prompting, loading) = checking_fail_fast();

    // When the project's remote is not reached over SSH
    let key = settle_git_key(
        &target,
        "https://github.com/acme/alpha.git",
        prompting,
        &loading,
    )
    .await;

    // Then no key is involved, and the target is not asked anything
    assert_eq!(
        (
            key.map_err(|refusal| refusal.to_string()),
            target.commands_run()
        ),
        (Ok(GitKey::NotOverSsh), Vec::<String>::new())
    );
}

#[tokio::test]
async fn an_unreachable_target_is_unavailable_rather_than_a_key_problem() {
    // Given a target its transport cannot reach
    let target = InMemoryShell::new("buildbox");
    target.is_unreachable("Could not resolve hostname buildbox");
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let refused = settle_git_key(&target, PROJECT_REMOTE, prompting, &loading)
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
    let (prompting, loading) = checking_fail_fast();

    // When the start settles the key, failing fast
    let refused = settle_git_key(&target.shell(), PROJECT_REMOTE, prompting, &loading)
        .await
        .expect_err("a locked key the agent lacks would need this machine");

    // Then the refusal is typed — a caller that can ask for the passphrase learns which key and
    // which agent — and a key loaded into that agent later is found at the stable link
    let KeyRefusal::NotLoaded { key, agent, .. } = &refused else {
        panic!("expected a NotLoaded refusal, got {refused:?}")
    };
    assert_eq!(
        (key, agent, target.stable_link()),
        (
            &target.key_path("id_ed25519"),
            &target.agent_socket(),
            Some(target.agent_socket())
        )
    );
}
