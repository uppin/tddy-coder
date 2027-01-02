//! A pull request's state as item signals, and which PRs a queue's items carry
//! (`#queue-truth` 7/12).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{AssignedPr, BadgeTone, ItemSignal, WorkItem, WorkQueue};
use tddy_work_queue_rules::item_signals::{SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS};
use tddy_work_queue_rules::pr_changes::{
    assigned_prs, cleared_pr_signals, items_with_running_checks, pr_signals, repo_of_pr_url,
    AssignedItemPr, PrChecks, PrSnapshot, PrState, PR_CHECKS_KEY, PR_KEYS, PR_MERGEABLE_KEY,
    PR_REVIEW_KEY, PR_STATE_KEY,
};

fn an_open_pr() -> PrSnapshot {
    PrSnapshot {
        number: 7,
        state: PrState::Open,
        head_sha: "abc".to_string(),
        checks: PrChecks::Passed,
        review: None,
        mergeable: Some(true),
    }
}

fn write_of(snapshot: &PrSnapshot, key: &str) -> SignalWrite {
    pr_signals(snapshot)
        .into_iter()
        .find(|write| write.key == key)
        .unwrap_or_else(|| panic!("no write for {key}"))
}

fn shown(snapshot: &PrSnapshot, key: &str) -> Option<(String, BadgeTone)> {
    write_of(snapshot, key)
        .value
        .map(|SignalValue { text, tone }| (text, tone))
}

fn failing(names: &[&str]) -> PrSnapshot {
    PrSnapshot {
        checks: PrChecks::Failed {
            names: names.iter().map(|name| name.to_string()).collect(),
        },
        ..an_open_pr()
    }
}

#[test]
fn a_snapshot_writes_every_pr_key_once() {
    let keys: Vec<String> = pr_signals(&an_open_pr())
        .into_iter()
        .map(|write| write.key)
        .collect();

    assert_eq!(keys, PR_KEYS.map(str::to_string).to_vec());
}

#[test]
fn clearing_a_pr_clears_every_pr_key() {
    assert!(cleared_pr_signals()
        .iter()
        .all(|write| write.value.is_none()));
    assert_eq!(cleared_pr_signals().len(), PR_KEYS.len());
}

#[test]
fn a_merged_pr_shows_merged_in_success() {
    let merged = PrSnapshot {
        state: PrState::Merged,
        ..an_open_pr()
    };

    assert_eq!(
        shown(&merged, PR_STATE_KEY),
        Some(("merged".to_string(), BadgeTone::Success))
    );
}

#[test]
fn a_pr_closed_without_merging_asks_for_attention() {
    let closed = PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    };

    assert_eq!(
        shown(&closed, PR_STATE_KEY),
        Some(("closed".to_string(), BadgeTone::Warning))
    );
}

#[test]
fn checks_that_failed_name_themselves_in_danger() {
    assert_eq!(
        shown(&failing(&["lint", "test"]), PR_CHECKS_KEY),
        Some(("checks failed: lint, test".to_string(), BadgeTone::Danger))
    );
}

#[test]
fn a_pr_with_no_checks_clears_the_checks_signal() {
    let none = PrSnapshot {
        checks: PrChecks::None,
        ..an_open_pr()
    };

    assert_eq!(shown(&none, PR_CHECKS_KEY), None);
}

#[test]
fn many_failing_checks_fit_the_signal_and_count_the_rest() {
    let names: Vec<String> = (0..30).map(|n| format!("check-{n}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();

    let (text, tone) = shown(&failing(&refs), PR_CHECKS_KEY).expect("shown");

    assert!(text.chars().count() <= MAX_SIGNAL_TEXT_CHARS, "{text}");
    assert!(
        text.starts_with("checks failed: check-0, check-1"),
        "{text}"
    );
    assert!(text.ends_with(" more"), "{text}");
    assert_eq!(tone, BadgeTone::Danger);
}

#[test]
fn one_check_too_long_to_name_is_counted() {
    let long = "x".repeat(200);

    let (text, _) = shown(&failing(&[&long]), PR_CHECKS_KEY).expect("shown");

    assert_eq!(text, "checks failed: 1 checks");
}

#[test]
fn a_review_asking_for_changes_warns_and_an_approval_succeeds() {
    let review = |decision: &str| PrSnapshot {
        review: Some(decision.to_string()),
        ..an_open_pr()
    };

    assert_eq!(
        shown(&review("CHANGES_REQUESTED"), PR_REVIEW_KEY),
        Some(("changes requested".to_string(), BadgeTone::Warning))
    );
    assert_eq!(
        shown(&review("APPROVED"), PR_REVIEW_KEY),
        Some(("approved".to_string(), BadgeTone::Success))
    );
    assert_eq!(shown(&an_open_pr(), PR_REVIEW_KEY), None);
}

#[test]
fn a_pr_that_cannot_merge_shows_conflicts_and_one_still_computed_shows_nothing() {
    let mergeable = |value: Option<bool>| PrSnapshot {
        mergeable: value,
        ..an_open_pr()
    };

    assert_eq!(
        shown(&mergeable(Some(false)), PR_MERGEABLE_KEY),
        Some(("conflicts".to_string(), BadgeTone::Danger))
    );
    assert_eq!(shown(&mergeable(None), PR_MERGEABLE_KEY), None);
}

#[test]
fn a_pr_url_names_its_repository() {
    assert_eq!(
        repo_of_pr_url("https://github.com/acme/app/pull/42"),
        Some("acme/app".to_string())
    );
    assert_eq!(repo_of_pr_url("https://github.com/"), None);
    assert_eq!(repo_of_pr_url("not a url"), None);
}

#[test]
fn a_queue_names_the_prs_its_items_carry() {
    let item = |id: &str, url: Option<&str>, number: u64| WorkItem {
        node_id: id.to_string(),
        pr: url.map(|url| AssignedPr {
            number,
            url: url.to_string(),
            head_branch: "b".to_string(),
        }),
        ..Default::default()
    };
    let queue = WorkQueue {
        nodes: vec![
            item("n1", Some("https://github.com/acme/app/pull/42"), 42),
            item("n2", None, 0),
            item("n3", Some("https://github.com/"), 9),
        ],
        ..Default::default()
    };

    assert_eq!(
        assigned_prs(&queue),
        vec![AssignedItemPr {
            item_id: "n1".to_string(),
            repo: "acme/app".to_string(),
            number: 42
        }]
    );
}

fn an_item_showing(id: &str, checks: PrChecks) -> WorkItem {
    let snapshot = PrSnapshot {
        checks,
        ..an_open_pr()
    };
    WorkItem {
        node_id: id.to_string(),
        signals: pr_signals(&snapshot)
            .into_iter()
            .filter_map(|write| {
                write.value.map(|SignalValue { text, tone }| ItemSignal {
                    key: write.key,
                    text,
                    tone,
                    source: "github-pr".to_string(),
                    since_unix_ms: 0,
                })
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn only_items_whose_pr_checks_read_running_take_a_ci_slot() {
    let queue = WorkQueue {
        nodes: vec![
            an_item_showing("building", PrChecks::Running),
            an_item_showing("green", PrChecks::Passed),
            an_item_showing(
                "red",
                PrChecks::Failed {
                    names: vec!["lint".to_string()],
                },
            ),
            an_item_showing("no-checks", PrChecks::None),
            WorkItem {
                node_id: "no-pr".to_string(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    assert_eq!(
        items_with_running_checks(&queue)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["building".to_string()]
    );
}
