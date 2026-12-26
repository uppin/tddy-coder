//! The findings a static `check` gives the operations whose anchors name items.

use std::path::Path;

use super::super::super::Finding;
use crate::{item_anchor, Anchor, Plan, RestructureError, Result};

/// The findings a static check gives the operations whose anchors name items: what can be
/// verified without a server — that each item lies in the module its file is — and, for an
/// operation that passes, that the rest needs `check --deep`.
///
/// One finding per operation: a refused prefix replaces the deep-check finding rather than joining
/// it. A refusal other than a malformed anchor (a manifest that cannot be read) is the check's own
/// error.
pub(super) fn item_anchor_findings(
    fs: &dyn tddy_fs_contract::Fs,
    plan: &Plan,
    root: &Path,
) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for (index, op) in plan.ops.iter().enumerate() {
        let names_items = op
            .anchors()
            .any(|anchor| matches!(anchor, Anchor::Item { .. } | Anchor::Items { .. }));
        if !names_items {
            continue;
        }
        let refused = op
            .anchors()
            .map(|anchor| item_anchor::prefix::refuse_a_foreign_prefix(fs, root, anchor))
            .find_map(std::result::Result::err);
        let detail = match refused {
            Some(RestructureError::MalformedPlan(reason)) => reason,
            Some(other) => return Err(other),
            None => format!(
                "{:?} in `{}` anchors by item, which only a deep check can resolve: its module \
                 prefix matches the file, and whether the item is there, unambiguous and unchanged \
                 needs `check --deep`",
                op.op,
                op.anchor.file()
            ),
        };
        findings.push(Finding {
            operation: index,
            detail,
        });
    }
    Ok(findings)
}
