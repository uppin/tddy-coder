//! A pull request's state as item signals (`#queue-truth` 7/12): what the queue writes on an item
//! when its assigned PR changes — state, checks, review, mergeability — so the orchestrator hears
//! one `work_queue` change instead of a separate `github_pr` record.

use tddy_changeset_format::changeset::{BadgeTone, WorkItem, WorkQueue};

use crate::item_signals::{SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS};

pub const PR_STATE_KEY: &str = "pr.state";
pub const PR_CHECKS_KEY: &str = "pr.checks";
/// What `pr.checks` reads while a PR has checks queued or running.
pub const CHECKS_RUNNING_TEXT: &str = "checks running";
pub const PR_REVIEW_KEY: &str = "pr.review";
pub const PR_MERGEABLE_KEY: &str = "pr.mergeable";

/// Every key a pull request writes on its item.
pub const PR_KEYS: [&str; 4] = [PR_STATE_KEY, PR_CHECKS_KEY, PR_REVIEW_KEY, PR_MERGEABLE_KEY];

/// Where a pull request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Draft,
    Open,
    Merged,
    Closed,
}

/// Its checks at the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrChecks {
    None,
    Running,
    Failed { names: Vec<String> },
    Passed,
}

/// What the queue knows of an item's pull request at one read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSnapshot {
    pub number: u64,
    pub state: PrState,
    pub head_sha: String,
    pub checks: PrChecks,
    /// GitHub's review decision (`APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`), if any.
    pub review: Option<String>,
    /// `None` while GitHub is still computing it.
    pub mergeable: Option<bool>,
}

/// The signal writes that make an item show `snapshot`: one per key, the unset ones cleared.
pub fn pr_signals(snapshot: &PrSnapshot) -> Vec<SignalWrite> {
    vec![
        set(PR_STATE_KEY, state_signal(snapshot.state)),
        set(PR_CHECKS_KEY, checks_signal(&snapshot.checks)),
        set(PR_REVIEW_KEY, review_signal(snapshot.review.as_deref())),
        set(PR_MERGEABLE_KEY, mergeable_signal(snapshot.mergeable)),
    ]
}

/// The writes that clear every `pr.*` signal — for a PR no longer assigned to the item.
pub fn cleared_pr_signals() -> Vec<SignalWrite> {
    PR_KEYS.iter().map(|key| set(key, None)).collect()
}

fn set(key: &str, value: Option<SignalValue>) -> SignalWrite {
    SignalWrite {
        key: key.to_string(),
        value,
    }
}

fn value(text: impl Into<String>, tone: BadgeTone) -> Option<SignalValue> {
    Some(SignalValue {
        text: text.into(),
        tone,
    })
}

fn state_signal(state: PrState) -> Option<SignalValue> {
    match state {
        PrState::Draft => value("draft", BadgeTone::Info),
        PrState::Open => value("open", BadgeTone::Info),
        PrState::Merged => value("merged", BadgeTone::Success),
        PrState::Closed => value("closed", BadgeTone::Warning),
    }
}

fn checks_signal(checks: &PrChecks) -> Option<SignalValue> {
    match checks {
        PrChecks::None => None,
        PrChecks::Running => value(CHECKS_RUNNING_TEXT, BadgeTone::Info),
        PrChecks::Passed => value("checks passed", BadgeTone::Success),
        PrChecks::Failed { names } => value(failed_text(names), BadgeTone::Danger),
    }
}

/// `checks failed: a, b`, naming as many checks as the signal's text holds and counting the rest.
fn failed_text(names: &[String]) -> String {
    listed_names("checks failed", "checks", names)
}

/// `lead: a, b`, naming as many of `names` as a signal's text holds and counting the rest (`lead: 3
/// <noun>` when not even the first fits); just `lead` when there are none.
pub fn listed_names(lead: &str, noun: &str, names: &[String]) -> String {
    if names.is_empty() {
        return lead.to_string();
    }
    let mut text = format!("{lead}: ");
    for (shown, name) in names.iter().enumerate() {
        let separator = if shown == 0 { "" } else { ", " };
        let rest = names.len() - shown - 1;
        let tail = if rest == 0 {
            String::new()
        } else {
            format!(" +{rest} more")
        };
        let fits = text.chars().count()
            + separator.chars().count()
            + name.chars().count()
            + tail.chars().count()
            <= MAX_SIGNAL_TEXT_CHARS;
        if !fits {
            let left = names.len() - shown;
            return if shown == 0 {
                format!("{lead}: {left} {noun}")
            } else {
                format!("{text} +{left} more")
            };
        }
        text.push_str(separator);
        text.push_str(name);
    }
    text
}

fn review_signal(review: Option<&str>) -> Option<SignalValue> {
    match review? {
        "APPROVED" => value("approved", BadgeTone::Success),
        "CHANGES_REQUESTED" => value("changes requested", BadgeTone::Warning),
        "REVIEW_REQUIRED" => value("review required", BadgeTone::Info),
        other => value(other.to_lowercase().replace('_', " "), BadgeTone::Info),
    }
}

fn mergeable_signal(mergeable: Option<bool>) -> Option<SignalValue> {
    match mergeable? {
        true => value("mergeable", BadgeTone::Success),
        false => value("conflicts", BadgeTone::Danger),
    }
}

/// Whether `item`'s `pr.state` signal reads merged or closed: its pull request is over.
pub fn pr_has_ended(item: &WorkItem) -> bool {
    let ended = [PrState::Merged, PrState::Closed].map(|state| state_signal(state).map(|v| v.text));
    item.signals.iter().any(|signal| {
        signal.key == PR_STATE_KEY && ended.iter().flatten().any(|text| *text == signal.text)
    })
}

/// The pull request an item carries, and the repository it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedItemPr {
    pub item_id: String,
    /// `owner/name`, as the PR's URL names it.
    pub repo: String,
    pub number: u64,
}

/// The pull requests `queue`'s items carry. An item whose PR URL names no repository carries none
/// that can be synced, so it is left out.
pub fn assigned_prs(queue: &WorkQueue) -> Vec<AssignedItemPr> {
    queue
        .nodes
        .iter()
        .filter_map(|item| {
            let pr = item.pr.as_ref()?;
            Some(AssignedItemPr {
                item_id: item.node_id.clone(),
                repo: repo_of_pr_url(&pr.url)?,
                number: pr.number,
            })
        })
        .collect()
}

/// The repository (`owner/name`) a pull request's URL (`https://<host>/<owner>/<name>/pull/<n>`)
/// names.
pub fn repo_of_pr_url(url: &str) -> Option<String> {
    let mut segments = url.split_once("://")?.1.split('/');
    let _host = segments.next()?;
    let owner = segments.next().filter(|owner| !owner.is_empty())?;
    let name = segments.next().filter(|name| !name.is_empty())?;
    Some(format!("{owner}/{name}"))
}

/// The items whose PR has checks running now, read from their `pr.checks` signal — what the CI-slot
/// hold counts against the queue's slots.
pub fn items_with_running_checks(queue: &WorkQueue) -> std::collections::BTreeSet<String> {
    queue
        .nodes
        .iter()
        .filter(|item| {
            item.signals
                .iter()
                .any(|signal| signal.key == PR_CHECKS_KEY && signal.text == CHECKS_RUNNING_TEXT)
        })
        .map(|item| item.node_id.clone())
        .collect()
}
