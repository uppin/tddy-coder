//! A group's rolled-up status (`#pr-groups` 1/5), derived from its members' own statuses.

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{GithubPrStatus, PrInternalStatus, WorkItem};
use tddy_service_interface::proto::work_queue::{GroupAttentionView, PrStatusView, WorkItemStatus};
use tddy_work_queue::group_rollup::{
    member_facts, rollup, rollup_view, AttentionReason, CheckCounts, MemberAttention, MemberFacts,
    MemberPhase, RollupPhase,
};

fn a_member(item_id: &str, phase: MemberPhase) -> MemberFacts {
    MemberFacts {
        item_id: item_id.to_string(),
        phase,
        internal_status: None,
        checks: CheckCounts::default(),
    }
}

fn with_status(member: MemberFacts, kind: &str) -> MemberFacts {
    MemberFacts {
        internal_status: Some(kind.to_string()),
        ..member
    }
}

fn with_checks(member: MemberFacts, running: u32, failed: u32, succeeded: u32) -> MemberFacts {
    MemberFacts {
        checks: CheckCounts {
            running,
            failed,
            succeeded,
        },
        ..member
    }
}

fn attention(item_id: &str, reason: AttentionReason) -> MemberAttention {
    MemberAttention {
        item_id: item_id.to_string(),
        reason,
    }
}

#[test]
fn a_group_is_merged_only_when_every_member_is_merged() {
    // Given
    let all_merged = [
        a_member("n1", MemberPhase::Merged),
        a_member("n2", MemberPhase::Merged),
    ];
    let one_left = [
        a_member("n1", MemberPhase::Merged),
        a_member("n2", MemberPhase::Closed),
    ];

    // When
    let phases = (rollup(&all_merged).phase, rollup(&one_left).phase);

    // Then
    assert_eq!(phases, (RollupPhase::Merged, RollupPhase::Closed));
}

#[test]
fn any_open_member_makes_the_group_open_and_the_counts_say_how_many_of_each() {
    // Given
    let members = [
        a_member("n1", MemberPhase::Merged),
        a_member("n2", MemberPhase::Open),
        a_member("n3", MemberPhase::Planned),
        a_member("n4", MemberPhase::Closed),
    ];

    // When
    let group = rollup(&members);

    // Then
    assert_eq!(
        (
            group.phase,
            group.member_count,
            group.merged,
            group.open,
            group.planned,
            group.closed
        ),
        (RollupPhase::Open, 4, 1, 1, 1, 1)
    );
}

#[test]
fn a_group_with_nothing_open_and_a_planned_member_is_planned() {
    // Given
    let members = [
        a_member("n1", MemberPhase::Merged),
        a_member("n2", MemberPhase::Planned),
    ];

    // When
    let phase = rollup(&members).phase;

    // Then
    assert_eq!(phase, RollupPhase::Planned);
}

#[test]
fn an_empty_group_reads_empty() {
    // Given — no members

    // When
    let group = rollup(&[]);

    // Then
    assert_eq!(
        (group.phase, group.member_count, group.attention),
        (RollupPhase::Empty, 0, vec![])
    );
}

#[test]
fn checks_are_summed_over_the_members() {
    // Given
    let members = [
        with_checks(a_member("n1", MemberPhase::Open), 1, 0, 12),
        with_checks(a_member("n2", MemberPhase::Open), 2, 1, 7),
    ];

    // When
    let checks = rollup(&members).checks;

    // Then
    assert_eq!(
        checks,
        CheckCounts {
            running: 3,
            failed: 1,
            succeeded: 19
        }
    );
}

#[test]
fn members_in_conflict_needing_repoint_blocked_or_failing_are_listed_for_attention() {
    // Given
    let members = [
        with_status(a_member("n1", MemberPhase::Open), "has-conflicts"),
        with_status(a_member("n2", MemberPhase::Open), "up-to-date"),
        with_status(a_member("n3", MemberPhase::Open), "needs-repoint"),
        with_checks(
            with_status(a_member("n4", MemberPhase::Open), "blocked"),
            0,
            2,
            5,
        ),
    ];

    // When
    let needs_attention = rollup(&members).attention;

    // Then
    assert_eq!(
        needs_attention,
        vec![
            attention("n1", AttentionReason::Conflicts),
            attention("n3", AttentionReason::NeedsRepoint),
            attention("n4", AttentionReason::Blocked),
            attention("n4", AttentionReason::ChecksFailed),
        ]
    );
}

#[test]
fn a_members_phase_comes_from_its_live_pr_else_its_record_else_planned() {
    // Given — n1's PR reads merged live; n2 has no live PR but its record says closed; n3 has neither
    let n1 = WorkItem {
        node_id: "n1".to_string(),
        ..WorkItem::default()
    };
    let n2 = WorkItem {
        node_id: "n2".to_string(),
        pr_status: Some(GithubPrStatus {
            phase: "closed".to_string(),
            url: None,
            error: None,
        }),
        internal_status: Some(PrInternalStatus {
            kind: "blocked".to_string(),
            note: None,
            source: "override".to_string(),
        }),
        ..WorkItem::default()
    };
    let n3 = WorkItem {
        node_id: "n3".to_string(),
        ..WorkItem::default()
    };
    let live_merged = WorkItemStatus {
        item_id: "n1".to_string(),
        pr: Some(PrStatusView {
            exists: true,
            number: 1096,
            state: "merged".to_string(),
            ..Default::default()
        }),
        checks_succeeded: 9,
        has_checks: true,
        ..Default::default()
    };
    let no_pr = |id: &str| WorkItemStatus {
        item_id: id.to_string(),
        pr: Some(PrStatusView::default()),
        ..Default::default()
    };

    // When
    let facts = [
        member_facts(&n1, &live_merged),
        member_facts(&n2, &no_pr("n2")),
        member_facts(&n3, &no_pr("n3")),
    ];

    // Then
    assert_eq!(
        facts,
        [
            with_checks(a_member("n1", MemberPhase::Merged), 0, 0, 9),
            with_status(a_member("n2", MemberPhase::Closed), "blocked"),
            a_member("n3", MemberPhase::Planned),
        ]
    );
}

#[test]
fn the_rollup_view_carries_the_phase_counts_checks_and_attention_words() {
    // Given
    let group = rollup(&[
        with_checks(a_member("n1", MemberPhase::Open), 0, 1, 3),
        a_member("n2", MemberPhase::Merged),
    ]);

    // When
    let view = rollup_view(&group);

    // Then
    assert_eq!(
        (
            view.phase.as_str(),
            view.member_count,
            view.merged,
            view.open,
            view.checks_failed,
            view.checks_succeeded,
            view.attention
        ),
        (
            "open",
            2,
            1,
            1,
            1,
            3,
            vec![GroupAttentionView {
                item_id: "n1".to_string(),
                reason: "checks-failed".to_string()
            }]
        )
    );
}
