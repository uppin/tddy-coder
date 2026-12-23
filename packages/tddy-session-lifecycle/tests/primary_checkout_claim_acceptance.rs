//! Acceptance tests: the primary-checkout claim — one live agent session at a time works in a
//! project's primary checkout (`main_repo_path`).
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Daemon — the primary-checkout
//! claim. NewSessionModal's **Main checkout** kind starts a writable agent session there by naming
//! it as the start's `repo_path`. A second start that would put another agent in the same checkout —
//! by `repo_path`, or by `work_on_selected_branch` reusing the checkout already on that branch — is
//! refused, naming the session holding it. A stopped (here: deleted) holder holds nothing, and a
//! session on a worktree of its own never held the checkout at all.
//!
//! The holder is a live tmux-run claude-cli session whose `claude` is a stub (`tmux_agent_support`).
//! Serial: the private tmux's socket directory is process-wide environment.

mod support;
mod tmux_agent_support;

use pretty_assertions::assert_eq;
use tddy_rpc::{Code, Request};
use tddy_service::proto::session::{SessionService as SessionServiceTrait, StartSessionRequest};

use tmux_agent_support::{
    a_claude_cli_start_request, a_daemon_with_a_private_tmux, TmuxAgentDaemon,
};

/// A start of a claude-cli session whose agent works in the project's primary checkout.
fn a_start_on_the_primary_checkout(daemon: &TmuxAgentDaemon) -> StartSessionRequest {
    StartSessionRequest {
        repo_path: daemon.primary_checkout().to_string_lossy().into_owned(),
        ..a_claude_cli_start_request(true, false)
    }
}

/// A start of a claude-cli session asking to work on `main` — the branch the primary checkout is on.
fn a_start_working_on_the_main_branch() -> StartSessionRequest {
    StartSessionRequest {
        branch_worktree_intent: "work_on_selected_branch".to_string(),
        selected_branch_to_work_on: "origin/main".to_string(),
        ..a_claude_cli_start_request(true, false)
    }
}

async fn the_start_of(
    daemon: &TmuxAgentDaemon,
    req: StartSessionRequest,
) -> Result<String, (Code, String)> {
    daemon
        .host
        .start_session(Request::direct(req))
        .await
        .map(|started| started.into_inner().session_id)
        .map_err(|status| (status.code(), status.message().to_string()))
}

/// Whether `refusal` is the claim's: FAILED_PRECONDITION naming the holding session.
fn names_the_holder(refusal: &(Code, String), holder: &str) -> (Code, bool) {
    (refusal.0, refusal.1.contains(holder))
}

#[tokio::test]
#[serial_test::serial]
async fn a_second_agent_session_on_a_held_primary_checkout_is_refused_naming_the_holder() {
    // Given a live agent session working in the primary checkout
    let daemon = a_daemon_with_a_private_tmux().await;
    let (holder, _tmux) = daemon
        .a_running_tmux_session_in(daemon.primary_checkout())
        .await;

    // When a second one is started there
    let refusal = the_start_of(&daemon, a_start_on_the_primary_checkout(&daemon))
        .await
        .expect_err("a second agent on a held primary checkout is refused");

    // Then
    assert_eq!(
        names_the_holder(&refusal, &holder),
        (Code::FailedPrecondition, true),
        "{refusal:?}"
    );
}

#[tokio::test]
#[serial_test::serial]
async fn selecting_the_main_branch_while_the_primary_checkout_is_held_is_refused_naming_the_holder()
{
    // Given a live agent session working in the primary checkout, which is on `main`
    let daemon = a_daemon_with_a_private_tmux().await;
    let (holder, _tmux) = daemon
        .a_running_tmux_session_in(daemon.primary_checkout())
        .await;

    // When a start asks to work on `main`, which would reuse that checkout
    let refusal = the_start_of(&daemon, a_start_working_on_the_main_branch())
        .await
        .expect_err("working on the held checkout's branch is refused");

    // Then
    assert_eq!(
        names_the_holder(&refusal, &holder),
        (Code::FailedPrecondition, true),
        "{refusal:?}"
    );
}

/// Guard: the claim is released with its holder. Holds today, and must keep holding.
#[tokio::test]
#[serial_test::serial]
async fn a_deleted_holder_releases_the_primary_checkout() {
    // Given the primary checkout's holder was deleted
    let daemon = a_daemon_with_a_private_tmux().await;
    let (holder, _tmux) = daemon
        .a_running_tmux_session_in(daemon.primary_checkout())
        .await;
    daemon.deletes(&holder).await;

    // When
    let started = the_start_of(&daemon, a_start_on_the_primary_checkout(&daemon)).await;

    // Then
    assert_eq!(started.is_ok(), true, "{started:?}");
}

/// Guard: only a session working in the primary checkout holds it. Holds today, and must keep
/// holding.
#[tokio::test]
#[serial_test::serial]
async fn a_session_on_its_own_worktree_does_not_hold_the_primary_checkout() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a live agent session on a worktree cut for it
    let daemon = a_daemon_with_a_private_tmux().await;
    let (_own_worktree_session, _tmux) = daemon.a_running_tmux_session().await;

    // When
    let started = the_start_of(&daemon, a_start_on_the_primary_checkout(&daemon)).await;

    // Then
    assert_eq!(started.is_ok(), true, "{started:?}");
}
