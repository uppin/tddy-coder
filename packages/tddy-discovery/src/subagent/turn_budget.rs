//! The turn budget a [`TurnRequest`](crate::api::subagent::turn_request::TurnRequest) runs under:
//! the caller's choice meets the interface's own bounds, and the clamp is reported.
//!
//! The request and its bounds live in the crate's interface; the clamp runs where the agent
//! definition's own budget is known — in the turn loop.

use crate::api::subagent::turn_request::{
    TurnRequest, SUBAGENT_MAX_TURNS_CEILING, SUBAGENT_MIN_TURNS,
};

/// How many turns one call may spend, and whether the ceiling cut the caller's request down.
pub(crate) struct TurnBudget {
    pub(crate) turns: u32,
    /// The budget actually applied, when it is smaller than the one asked for; `None` when the
    /// caller got what it asked for, so the field means something whenever it is set.
    pub(crate) clamped_to: Option<u32>,
}

/// The budget this call actually runs under, given the agent definition's own.
///
/// The caller's choice wins where it made one, because it is choosing how long *this* search
/// may take rather than what the agent runs against — the endpoint, model and credential stay
/// the operator's alone. Only the caller's figure meets the bounds: the definition's budget is
/// the operator's own configuration, and clamping it here would quietly override a deliberate
/// setting nobody in this call asked to change.
///
/// **The floor matters as much as the ceiling, and for a sharper reason.** The turn loop runs
/// `0..turns`, so a budget of zero runs no turns: nothing is read, no tool call fails, and the
/// total-outage guard — which fires on a failure having *happened* — has nothing to fire on.
/// Control then reaches the synthesis turn, which asks a model to cite file:line locations
/// against a history holding only the prompt. That is the 2026-09-26 fabrication reached
/// through a caller-controlled field with no tool outage anywhere, so zero is clamped up to
/// one rather than passed through.
pub(crate) fn budget_within(request: &TurnRequest, definitions_budget: u32) -> TurnBudget {
    match request.requested_max_turns() {
        None => TurnBudget {
            turns: definitions_budget,
            clamped_to: None,
        },
        Some(asked) if asked > SUBAGENT_MAX_TURNS_CEILING => TurnBudget {
            turns: SUBAGENT_MAX_TURNS_CEILING,
            clamped_to: Some(SUBAGENT_MAX_TURNS_CEILING),
        },
        Some(asked) if asked < SUBAGENT_MIN_TURNS => TurnBudget {
            turns: SUBAGENT_MIN_TURNS,
            clamped_to: Some(SUBAGENT_MIN_TURNS),
        },
        Some(asked) => TurnBudget {
            turns: asked,
            clamped_to: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::subagent::transcript::MessageId;
    use crate::api::subagent::turn_request::TurnRequest;

    const THE_DEFINITIONS_BUDGET: u32 = 10;

    #[test]
    fn a_request_with_no_budget_of_its_own_runs_on_the_definitions() {
        // Given / When
        let budget = budget_within(&TurnRequest::prompting("find it"), THE_DEFINITIONS_BUDGET);

        // Then
        assert_eq!(budget.turns, THE_DEFINITIONS_BUDGET);
        assert_eq!(budget.clamped_to, None);
    }

    #[test]
    fn a_callers_budget_replaces_the_definitions() {
        // Given / When
        let budget = budget_within(
            &TurnRequest::prompting("find it").within_turns(7),
            THE_DEFINITIONS_BUDGET,
        );

        // Then
        assert_eq!(budget.turns, 7);
        assert_eq!(budget.clamped_to, None);
    }

    #[test]
    fn a_budget_above_the_ceiling_is_cut_to_it_and_says_so() {
        // Given / When
        let budget = budget_within(
            &TurnRequest::prompting("find it").within_turns(SUBAGENT_MAX_TURNS_CEILING * 10),
            THE_DEFINITIONS_BUDGET,
        );

        // Then
        assert_eq!(budget.turns, SUBAGENT_MAX_TURNS_CEILING);
        assert_eq!(budget.clamped_to, Some(SUBAGENT_MAX_TURNS_CEILING));
    }

    #[test]
    fn a_definitions_budget_above_the_ceiling_is_the_operators_choice_and_stands() {
        // Given a definition an operator wrote a large budget into, and a caller that asks for
        // nothing
        // When
        let budget = budget_within(&TurnRequest::resuming(), SUBAGENT_MAX_TURNS_CEILING * 2);

        // Then
        assert_eq!(budget.turns, SUBAGENT_MAX_TURNS_CEILING * 2);
        assert_eq!(budget.clamped_to, None);
    }

    #[test]
    fn a_rewind_takes_the_worktree_back_by_default() {
        assert!(TurnRequest::resuming()
            .from_message(MessageId::from("m3".to_string()))
            .resets_worktree());
    }

    #[test]
    fn keeping_the_worktree_opts_a_rewind_out_of_the_reset() {
        assert!(!TurnRequest::resuming()
            .from_message(MessageId::from("m3".to_string()))
            .keeping_worktree()
            .resets_worktree());
    }

    #[test]
    fn a_turn_takes_in_the_callers_files_by_default() {
        assert!(TurnRequest::prompting("go on").syncs_worktree());
    }

    #[test]
    fn without_sync_turns_the_sync_off() {
        assert!(!TurnRequest::resuming().without_sync().syncs_worktree());
    }
}
