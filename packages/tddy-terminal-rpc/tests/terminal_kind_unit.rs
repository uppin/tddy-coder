//! `requested_kind`: which terminal a `StartTerminalSession` names, including a tmux
//! terminal and the tmux session it attaches to.
//!
//! Feature: docs/ft/daemon/terminal-sessions.md § tmux terminals (`#session-tabs 3/7`)

use tddy_rpc::Code;
use tddy_terminal_rpc::{requested_kind, TerminalKind};

#[test]
fn a_tmux_kind_with_a_session_is_a_tmux_terminal_attached_to_it() {
    // When
    let kind = requested_kind("tmux", " alpha ").expect("a tmux terminal");

    // Then
    assert_eq!(
        kind,
        TerminalKind::Tmux {
            session: "alpha".to_string()
        }
    );
}

#[test]
fn a_tmux_kind_without_a_session_is_refused_as_invalid_argument() {
    // When
    let refusal = requested_kind("tmux", "  ").unwrap_err();

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
}

#[test]
fn bash_and_harness_kinds_are_read_as_before() {
    assert_eq!(requested_kind("", "").unwrap(), TerminalKind::Bash);
    assert_eq!(requested_kind("bash", "").unwrap(), TerminalKind::Bash);
    assert_eq!(
        requested_kind(" warp-cli ", "").unwrap(),
        TerminalKind::Agent("warp-cli".to_string())
    );
}
