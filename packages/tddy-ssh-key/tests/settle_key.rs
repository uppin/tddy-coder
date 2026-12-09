//! The key loader's own rules: how long a loaded key stays, how long the operator has, which host
//! a remote is, what a refusal is, and the one shell nothing is checked on (`#key-unlock` 1/7).
//!
//! The loader's check-ask-load-recheck runs against real `ssh-keygen` and `ssh-agent` in
//! `tddy-agent-launch`'s target and clone suites; this file needs no process.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-agent-key-loader-prd.md

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_remote_shell::{AgentForwarding, InMemoryShell, ShellAddress};
use tddy_rpc::Code;
use tddy_ssh_key::{
    settle_git_key, GitKey, KeyLifetime, KeyLoading, KeyPrompting, KeyRefusal, KeySite, PromptWait,
    SshDestination,
};

fn a_target() -> ShellAddress {
    ShellAddress::new("ssh", "build-box")
}

#[test]
fn a_key_lifetime_left_unset_is_eight_hours_given_to_ssh_add_as_28800_seconds() {
    // Given a daemon config naming no lifetime
    let configured = None;

    // When the loader reads it
    let lifetime = KeyLifetime::from_config_seconds(configured);

    // Then keys stay a working day, and ssh-add is told so in seconds
    assert_eq!(
        (lifetime, lifetime.as_ssh_add_seconds()),
        (KeyLifetime::default(), 28_800)
    );
}

#[test]
fn a_configured_lifetime_is_given_to_ssh_add_as_configured() {
    // Given a daemon config naming half an hour
    let configured = Some(1800);

    // When the loader reads it
    let lifetime = KeyLifetime::from_config_seconds(configured);

    // Then ssh-add is told 1800 seconds, the same as a lifetime of thirty minutes
    assert_eq!(lifetime.as_ssh_add_seconds(), 1800);
    assert_eq!(lifetime, KeyLifetime::of(Duration::from_secs(30 * 60)));
}

#[test]
fn a_start_prompt_waits_two_minutes_and_a_mid_session_prompt_ten() {
    assert_eq!(
        (PromptWait::AtStart.ttl(), PromptWait::MidSession.ttl()),
        (Duration::from_secs(120), Duration::from_secs(600))
    );
}

#[test]
fn a_git_url_over_ssh_names_its_host_and_an_explicit_port() {
    assert_eq!(
        [
            SshDestination::of_git_url("git@github.com:acme/alpha.git"),
            SshDestination::of_git_url("ssh://git@git.example.com:2222/acme/alpha.git"),
            SshDestination::of_git_url("https://github.com/acme/alpha.git"),
            SshDestination::of_git_url("/srv/git/alpha.git"),
        ],
        [
            Some(SshDestination::to("github.com")),
            Some(SshDestination::to("git.example.com").with_options(["-p", "2222"])),
            None,
            None,
        ]
    );
}

#[test]
fn a_key_refusal_is_a_failed_precondition_naming_the_key_and_ssh_add() {
    // Given a key with a passphrase that the agent does not hold
    let refusal = KeyRefusal::NotLoaded {
        shell: a_target(),
        ssh_host: "github.com".to_string(),
        key: "/home/ada/.ssh/id_ed25519".to_string(),
        agent: "/run/user/1000/ssh-agent.socket".to_string(),
    };

    // When it is the start's answer
    let status = refusal.status();

    // Then it is a precondition the operator can fix, and says how
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert!(
        status
            .message()
            .contains("ssh-add /home/ada/.ssh/id_ed25519"),
        "{}",
        status.message()
    );
}

#[test]
fn a_machine_that_cannot_be_reached_is_unavailable_not_a_key_problem() {
    // Given a target that did not answer
    let refusal = KeyRefusal::Unreachable {
        shell: a_target(),
        reason: "ssh: connect to host build-box port 22: Connection refused".to_string(),
    };

    // When it is the start's answer
    let status = refusal.status();

    // Then it is the transport's failure, carrying its words
    assert_eq!(status.code(), Code::Unavailable);
    assert!(
        status.message().contains("Connection refused"),
        "{}",
        status.message()
    );
}

#[tokio::test]
async fn a_shell_that_forwards_the_operators_agent_is_never_checked() {
    // Given a target shell that forwards the operator's agent
    let shell = InMemoryShell::new("build-box");
    shell.forwarding_agent(AgentForwarding::On);

    // When a start settles its git key there, failing fast
    let settled = settle_git_key(
        &shell,
        "git@github.com:acme/alpha.git",
        KeyPrompting::FailFast,
        &KeyLoading {
            lifetime: KeyLifetime::default(),
            site: KeySite::Target,
        },
    )
    .await;

    // Then nothing ran on the target: the forwarded agent is the answer
    assert_eq!(settled, Ok(GitKey::ForwardedAgent));
    assert_eq!(shell.commands_run(), Vec::<String>::new());
}
