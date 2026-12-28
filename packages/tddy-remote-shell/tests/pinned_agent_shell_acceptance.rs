//! A shell that pins every command's ssh agent to the target's stable link (`#target-key` 1/3).
//!
//! A target session that does not forward the operator's agent reaches git through the target's
//! own agent, at `$HOME/.ssh/tddy-agent.sock`. That holds for each command the session runs there:
//! a one-shot (the clone, git), a streamed one (git packs) and the interactive one (the agent, a
//! re-attach).

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_remote_shell::{AgentForwarding, LocalShell, PinnedAgentShell, RemoteShell};
use tddy_remote_shell_testing::{ExecRequest, FileMode, InMemoryShell, ShellAddress, ShellCall};

/// What `$SSH_AUTH_SOCK` must read as on a target whose login home is `home`.
fn the_stable_link_under(home: &str) -> String {
    format!("{home}/.ssh/tddy-agent.sock")
}

#[tokio::test]
async fn a_command_run_through_a_pinned_shell_sees_the_stable_agent_link() {
    // Given this machine as the target, pinned
    let shell = PinnedAgentShell::new(Arc::new(LocalShell::new()));
    let home = std::env::var("HOME").expect("the test runs with a HOME");

    // When a command prints the agent socket it was given
    let output = shell
        .exec(ExecRequest::new("printf %s \"$SSH_AUTH_SOCK\""))
        .await
        .expect("the local shell runs");

    // Then it is the link, expanded under the target's own home — not this daemon's socket
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        the_stable_link_under(&home)
    );
}

#[tokio::test]
async fn the_stable_link_is_exported_to_the_programs_a_command_starts() {
    // Given this machine as the target, pinned
    let shell = PinnedAgentShell::new(Arc::new(LocalShell::new()));
    let home = std::env::var("HOME").expect("the test runs with a HOME");

    // When the command starts a child that reads its environment — as git starts ssh
    let output = shell
        .exec(ExecRequest::new("sh -c 'printf %s \"$SSH_AUTH_SOCK\"'"))
        .await
        .expect("the local shell runs");

    // Then the child sees the link too
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        the_stable_link_under(&home)
    );
}

#[test]
fn an_interactive_command_through_a_pinned_shell_is_given_the_stable_agent_link() {
    // Given a target, pinned
    let target = InMemoryShell::new("buildbox");
    let shell = PinnedAgentShell::new(Arc::new(target.clone()));

    // When the agent's terminal command is asked for
    let _ = shell.interactive("exec tmux new-session -A -s tddy-s1");

    // Then the target is asked for the command with the link exported ahead of it
    assert_eq!(
        target.calls(),
        [ShellCall::Interactive(
            "SSH_AUTH_SOCK=\"$HOME/.ssh/tddy-agent.sock\"; export SSH_AUTH_SOCK; \
             exec tmux new-session -A -s tddy-s1"
                .to_string()
        )]
    );
}

#[test]
fn a_pinned_shell_keeps_its_inner_shells_address_and_forwarding_choice() {
    // Given a target that does not forward, pinned
    let target = InMemoryShell::new("buildbox");
    let shell = PinnedAgentShell::new(Arc::new(target));

    // When / Then it is addressed and reports forwarding as its inner shell does
    assert_eq!(
        shell.address(),
        ShellAddress::new(InMemoryShell::TRANSPORT, "buildbox")
    );
    assert_eq!(shell.agent_forwarding(), AgentForwarding::Off);
}

#[tokio::test]
async fn a_file_written_through_a_pinned_shell_is_written_on_the_inner_shell() {
    // Given a target, pinned
    let target = InMemoryShell::new("buildbox");
    let shell = PinnedAgentShell::new(Arc::new(target.clone()));

    // When a session file is written through it
    shell
        .write_file(
            "/home/dev/.tddy/agents/s1.pid",
            b"4242",
            FileMode::OwnerOnly,
        )
        .await
        .expect("the write reaches the target");

    // Then the target holds it, written once, exactly as given
    assert_eq!(
        target.file("/home/dev/.tddy/agents/s1.pid"),
        Some(b"4242".to_vec())
    );
}
