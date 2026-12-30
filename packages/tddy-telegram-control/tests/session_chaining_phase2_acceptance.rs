//! Phase 2 session chaining acceptance (PRD Testing Plan §2–4).
//!
//! **RED**: these tests assert production wiring exists in `telegram_bot` / `telegram_session_control`.
//! They fail until live `tcp:` dispatch, chain integration-base merge, and explicit-operator merge land.

use std::path::{Path, PathBuf};

use tddy_session_store_api::api::error::WorkflowError;
use tddy_session_worktree_api::api::session_worktrees::{ChainParent, SessionWorktrees};

/// Session worktrees no call is expected on: an explicit override returns before any of them.
struct UnreachableSessionWorktrees;

impl SessionWorktrees for UnreachableSessionWorktrees {
    fn persisted_integration_base(&self, _: &Path, _: &Path) -> Result<String, String> {
        unreachable!("an explicit override reads no persisted base")
    }
    fn set_up_with_integration_base(&self, _: &Path, _: &Path, _: &str) -> Result<PathBuf, String> {
        unreachable!("an explicit override sets up no worktree")
    }
    fn chain_base_of_parent(&self, _: ChainParent<'_>, _: &Path) -> Result<String, WorkflowError> {
        unreachable!("an explicit override reads no parent")
    }
    fn integrate_chain_base(
        &self,
        _: ChainParent<'_>,
        _: &Path,
        _: &Path,
        _: &str,
    ) -> Result<(), WorkflowError> {
        unreachable!("an explicit override integrates nothing")
    }
}

fn telegram_bot_rs() -> &'static str {
    include_str!("../src/telegram_bot.rs")
}

/// `telegram_session_control/workflow_spawn.rs` — defines the chain-base merge and wires the
/// `tddy-core` chain-base helpers into it.
fn workflow_spawn_rs() -> &'static str {
    include_str!("../src/telegram_session_control/workflow_spawn.rs")
}

/// `telegram_session_control/workflow_launch.rs` — holds the Telegram spawn path that calls the
/// merge (it left `pickers.rs` in `2026-10-22-telegram-satellite`).
fn workflow_launch_rs() -> &'static str {
    include_str!("../src/telegram_session_control/workflow_launch.rs")
}

/// **live_telegram_bot_dispatches_tcp_chain_parent_callback** — long-polling `telegram_callback_handler`
/// must parse `tcp:p:<parent_tail8>|s:<child_uuid>`, authorize the chat, resolve the child session directory under
/// `sessions_base`, and call [`TelegramSessionControlHarness::handle_chain_parent_callback`] (same as harness).
#[test]
fn live_telegram_bot_dispatches_tcp_chain_parent_callback() {
    // Given
    let src = telegram_bot_rs();

    // When / Then
    assert!(
        src.contains("parse_telegram_chain_parent_callback")
            && src.contains("handle_chain_parent_callback"),
        "telegram_callback_handler must route tcp: callbacks through parse_telegram_chain_parent_callback \
         and invoke handle_chain_parent_callback on the harness (PRD: live Telegram tcp: routing)"
    );
    assert!(
        tddy_telegram_control::telegram_bot::session_chaining_phase2_live_tcp_dispatch_ready(),
        "Phase 2 GREEN: live tcp: dispatch must flip session_chaining_phase2_live_tcp_dispatch_ready when end-to-end wiring is verified"
    );
}

/// **telegram_chain_child_persists_parent_chain_base_on_default_flow** — when `.session.yaml` has
/// `previous_session_id`, the project → integration-base → spawn pipeline must apply
/// `resolve_chain_integration_base_ref_from_parent_session` / `integrate_chain_base_into_session_worktree_bootstrap`
/// so default flows match [`session_chain_acceptance`].
#[test]
fn telegram_chain_child_persists_parent_chain_base_on_default_flow() {
    // Given
    let src = workflow_spawn_rs();

    // When / Then
    assert!(
        src.contains("integrate_chain_base") || src.contains("chain_base_of_parent"),
        "telegram_session_control must wire the session-worktree chain base operations for chained children \
         (PRD: default integration-base consistent with parent session)"
    );
    assert!(
        tddy_telegram_control::telegram_session_control::session_chaining_phase2_chain_base_merge_ready(),
        "Phase 2 GREEN: flip session_chaining_phase2_chain_base_merge_ready when default-flow chain base wiring is complete"
    );
}

/// **telegram_chain_explicit_branch_choice_not_silently_dropped** — explicit operator selections for
/// integration base / branch intent must remain authoritative per documented merge rules when a parent
/// chain applies.
#[test]
fn telegram_chain_explicit_branch_choice_not_silently_dropped() {
    // Given
    let src = workflow_launch_rs();

    // When / Then
    assert!(
        src.contains("merge_chain_integration_base_with_explicit_operator_overrides"),
        "Implement documented merge of parent-derived chain base with explicit operator overrides; \
         expected symbol merge_chain_integration_base_with_explicit_operator_overrides (or keep this \
         assertion in sync with the chosen API name)"
    );
    assert!(
        tddy_telegram_control::telegram_session_control::merge_chain_integration_base_with_explicit_operator_overrides(
            &UnreachableSessionWorktrees,
            ChainParent {
                sessions_root: std::path::Path::new("/nonexistent-sessions-root"),
                parent_session_id: "parent-id",
            },
            std::path::Path::new("/nonexistent-child"),
            std::path::Path::new("/nonexistent-repo"),
            Some("origin/explicit-override"),
        )
        .is_ok(),
        "Phase 2 GREEN: merge must succeed for valid fixtures when explicit overrides are honored"
    );
}
