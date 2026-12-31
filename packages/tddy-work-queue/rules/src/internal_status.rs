//! Derivation of a stack node's [`PrInternalStatus`] (the action-needed signal) from the
//! assembled [`NodeView`]s + live GitHub state, plus the agent-override reconciliation rule.

use tddy_changeset_format::changeset::{PrInternalStatus, WorkQueue};

use crate::node_views::{effective_base_ref, NodeView, PrLiveStatus};

const SOURCE_DERIVED: &str = "derived";
const SOURCE_OVERRIDE: &str = "override";

/// Strip a leading `origin/` so a GitHub PR base (`"master"`) compares equal to an effective
/// base ref (`"origin/master"`).
fn base_branch(reference: &str) -> &str {
    reference.strip_prefix("origin/").unwrap_or(reference)
}

/// True when every parent dependency of `view` has a merged PR (vacuously true for a root).
fn all_parents_merged(view: &NodeView, views: &[NodeView]) -> bool {
    view.parent_dep_ids.iter().all(|parent_id| {
        views
            .iter()
            .find(|other| &other.node_id == parent_id)
            .is_some_and(|parent| matches!(parent.pr, PrLiveStatus::Merged))
    })
}

/// Compute the derived internal status for every node view.
///
/// - merged PR → `merged`
/// - open PR whose base no longer matches its effective base → `needs-repoint`
/// - open PR with all dependencies merged and base up to date → `ready-to-merge`
/// - otherwise → `up-to-date`
///
/// Every result is stamped `source = "derived"`; conflict detection (`has-conflicts`) and manual
/// states (`blocked`) are produced by the tools, not here.
pub fn derive_internal_status(
    views: &[NodeView],
    default_branch: &str,
) -> Vec<(String, PrInternalStatus)> {
    views
        .iter()
        .map(|view| {
            let kind = match &view.pr {
                PrLiveStatus::Merged => "merged",
                PrLiveStatus::Open { base, .. } => {
                    let effective = effective_base_ref(&view.node_id, views, default_branch);
                    if base_branch(base) != base_branch(&effective) {
                        "needs-repoint"
                    } else if all_parents_merged(view, views) {
                        "ready-to-merge"
                    } else {
                        "up-to-date"
                    }
                }
                PrLiveStatus::None | PrLiveStatus::Queued | PrLiveStatus::Closed => "up-to-date",
            };
            (
                view.node_id.clone(),
                PrInternalStatus {
                    kind: kind.to_string(),
                    note: None,
                    source: SOURCE_DERIVED.to_string(),
                },
            )
        })
        .collect()
}

/// Override-wins reconciliation: an agent-set status (`source == "override"`) is preserved;
/// otherwise the freshly derived status is used.
pub fn reconcile_internal_status(
    existing: Option<&PrInternalStatus>,
    derived: PrInternalStatus,
) -> PrInternalStatus {
    match existing {
        Some(current) if current.source == SOURCE_OVERRIDE => current.clone(),
        _ => derived,
    }
}

/// The explicit lifecycle statuses an operator or orchestrator sets on a work item, as a closed
/// typed set. `done` is finished *without* a merge (an investigation that paid off, a decision
/// that went elsewhere); `merged` and `closed` say what happened to the pull request itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplicitStatus {
    Done,
    OnHold,
    Blocked,
    Merged,
    Closed,
}

impl ExplicitStatus {
    /// Every settable kind, in the order the UI's menu offers them.
    pub const ALL: &'static [ExplicitStatus] = &[
        ExplicitStatus::Done,
        ExplicitStatus::OnHold,
        ExplicitStatus::Blocked,
        ExplicitStatus::Merged,
        ExplicitStatus::Closed,
    ];

    /// The kind string the status is stored and addressed by.
    pub fn kind(self) -> &'static str {
        match self {
            ExplicitStatus::Done => "done",
            ExplicitStatus::OnHold => "on-hold",
            ExplicitStatus::Blocked => "blocked",
            ExplicitStatus::Merged => "merged",
            ExplicitStatus::Closed => "closed",
        }
    }

    /// True when the status says the item needs no further work — the rows a "hide finished"
    /// toggle may conceal.
    pub fn is_finished(self) -> bool {
        matches!(
            self,
            ExplicitStatus::Done | ExplicitStatus::Merged | ExplicitStatus::Closed
        )
    }
}

/// What a status-setting call asks for, after validation: stamp an explicit status, or drop the
/// explicit one so derivation takes over again.
#[derive(Clone, Debug, PartialEq)]
pub enum StatusRequest {
    Set(PrInternalStatus),
    ClearToDerived,
}

/// The kinds a status-setting call names, settable ones first and the clear word last — the list
/// a refusal reads out.
const SETTABLE_KIND_MESSAGE: &str = "done, on-hold, blocked, merged, closed, derived";

/// Parse a caller's `kind` + note into a [`StatusRequest`].
///
/// `blocked` requires a non-blank reason — a blocked row nobody can act on is worse than no
/// status at all. The four other settable kinds take an optional note. `derived` clears an
/// explicit status back to derivation. A derived-only kind (`needs-repoint`, `has-conflicts`,
/// `ready-to-merge`, `up-to-date`) is never settable: those are the queue's own reading of the
/// live PR state, and an operator writing one by hand would only be stamping a snapshot that the
/// next refresh contradicts.
pub fn parse_status_request(kind: &str, note: Option<&str>) -> Result<StatusRequest, String> {
    let trimmed = note.map(str::trim).filter(|note| !note.is_empty());
    let status = |explicit: ExplicitStatus| {
        Ok(StatusRequest::Set(PrInternalStatus {
            kind: explicit.kind().to_string(),
            note: trimmed.map(|note| note.to_string()),
            source: SOURCE_OVERRIDE.to_string(),
        }))
    };
    match kind.trim() {
        "done" => status(ExplicitStatus::Done),
        "on-hold" => status(ExplicitStatus::OnHold),
        "blocked" => match trimmed {
            Some(note) => Ok(StatusRequest::Set(PrInternalStatus {
                kind: ExplicitStatus::Blocked.kind().to_string(),
                note: Some(note.to_string()),
                source: SOURCE_OVERRIDE.to_string(),
            })),
            None => Err(format!(
                "a blocked status requires a note naming the reason; the settable kinds are \
                 {SETTABLE_KIND_MESSAGE}"
            )),
        },
        "merged" => status(ExplicitStatus::Merged),
        "closed" => status(ExplicitStatus::Closed),
        "derived" => Ok(StatusRequest::ClearToDerived),
        other => Err(format!(
            "unknown status kind '{other}'; the settable kinds are {SETTABLE_KIND_MESSAGE}"
        )),
    }
}

/// Apply a validated [`StatusRequest`] to a node's current status.
///
/// A `Set` stamps the explicit status straight over whatever stood there — an override replaces
/// an override, and an override outranks a derived status by construction. A `ClearToDerived`
/// drops an explicit status so derivation takes over again, and leaves a derived status alone:
/// clearing what was never explicit is the no-op the caller means.
pub fn apply_status_request(
    existing: Option<PrInternalStatus>,
    request: StatusRequest,
) -> Option<PrInternalStatus> {
    match request {
        StatusRequest::Set(status) => Some(status),
        StatusRequest::ClearToDerived => match existing {
            Some(current) if current.source != SOURCE_OVERRIDE => Some(current),
            _ => None,
        },
    }
}

/// The one way a status write on a queue can fail: it holds no such item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchItem(pub String);

/// Apply `request` to `item_id`'s status on `queue`, refusing an item the queue does not hold.
pub fn set_item_status(
    queue: &mut WorkQueue,
    item_id: &str,
    request: StatusRequest,
) -> Result<(), NoSuchItem> {
    let item = queue
        .nodes
        .iter_mut()
        .find(|item| item.node_id == item_id)
        .ok_or_else(|| NoSuchItem(item_id.to_string()))?;
    item.internal_status = apply_status_request(item.internal_status.take(), request);
    Ok(())
}
