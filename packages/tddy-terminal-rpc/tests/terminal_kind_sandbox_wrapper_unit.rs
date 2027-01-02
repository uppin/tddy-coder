//! `requested_wrapped_kind` with a `sandbox` wrapper: the login shell run in a jail of
//! its own is accepted, and nothing but an agent is (`terminal_kind_sandbox_agent_unit`,
//! `#session-liveness` 7/8) — a sandbox wraps no other wrapper.
//!
//! PRD: docs/ft/daemon/session-liveness.md (A sandboxed session's tabs) (`#session-liveness` 5/8)

use std::collections::HashMap;

use pretty_assertions::assert_eq;
use tddy_rpc::Code;
use tddy_terminal_rpc::{requested_wrapped_kind, TerminalKind, SANDBOX_WRAPPER_KIND};
use tddy_terminal_rpc_interface::proto::terminal_session::LaunchNode;

fn a_wrapper(kind: &str) -> LaunchNode {
    LaunchNode {
        kind: kind.to_string(),
        properties: HashMap::new(),
    }
}

#[test]
fn bash_wrapped_in_sandbox_is_a_sandboxed_shell() {
    // When
    let kind = requested_wrapped_kind("bash", "", &[a_wrapper(SANDBOX_WRAPPER_KIND)])
        .expect("a jailed shell");

    // Then
    assert_eq!(kind, TerminalKind::SandboxedShell);
}

#[test]
fn an_empty_kind_wrapped_in_sandbox_is_a_sandboxed_shell() {
    // When
    let kind = requested_wrapped_kind(" ", "", &[a_wrapper(SANDBOX_WRAPPER_KIND)])
        .expect("a jailed shell");

    // Then
    assert_eq!(kind, TerminalKind::SandboxedShell);
}

#[test]
fn a_tmux_attach_wrapped_in_sandbox_is_refused() {
    // When
    let refusal =
        requested_wrapped_kind("tmux", "work", &[a_wrapper(SANDBOX_WRAPPER_KIND)]).unwrap_err();

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
}

#[test]
fn a_sandbox_wrapping_a_tmux_wrapper_is_refused_naming_it() {
    // When
    let refusal = requested_wrapped_kind(
        "claude-cli",
        "",
        &[a_wrapper(SANDBOX_WRAPPER_KIND), a_wrapper("tmux")],
    )
    .unwrap_err();

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
    assert!(
        refusal.message().contains("\"tmux\""),
        "the refusal names the wrapper inside the sandbox: {}",
        refusal.message()
    );
}

#[test]
fn a_shell_in_a_sandbox_inside_a_sandbox_is_refused() {
    // When
    let refusal = requested_wrapped_kind(
        "bash",
        "",
        &[
            a_wrapper(SANDBOX_WRAPPER_KIND),
            a_wrapper(SANDBOX_WRAPPER_KIND),
        ],
    )
    .unwrap_err();

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
}
