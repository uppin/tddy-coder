//! [`PlanListing`] over the JSONL plan codec.

use crate::api::plan_listing::{PlanListing, PlanListingError, PlannedOperation};
use crate::{Anchor, Plan, RefactorOp};

/// Lists a JSONL plan's operations.
pub struct JsonlPlanListing;

impl PlanListing for JsonlPlanListing {
    fn operations(&self, jsonl: &str) -> Result<Vec<PlannedOperation>, PlanListingError> {
        let mut plan =
            Plan::parse(jsonl).map_err(|err| PlanListingError::NotAPlan(err.to_string()))?;
        plan.assign_missing_op_ids();
        plan.ops.iter().map(planned_operation).collect()
    }
}

fn planned_operation(op: &RefactorOp) -> Result<PlannedOperation, PlanListingError> {
    let kind = serde_json::to_value(op.op)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .ok_or(PlanListingError::UnnamedKind)?;
    Ok(PlannedOperation {
        id: op.id.as_ref().map(|id| id.0.clone()).unwrap_or_default(),
        kind,
        item: anchor_item(&op.anchor),
        file: op.anchor.file().to_string(),
        group: op.group.clone().unwrap_or_default(),
    })
}

/// The item or symbol path an anchor names; empty for a range.
fn anchor_item(anchor: &Anchor) -> String {
    match anchor {
        Anchor::Symbol { path, .. } => path.clone(),
        Anchor::Item { item, .. } => item.to_string(),
        Anchor::Items { items, .. } => items
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        Anchor::Range { .. } => String::new(),
    }
}
