//! Numbering a work queue: the operator's reading order (`display_order`) and node ids.

use tddy_changeset_format::changeset::{WorkItem, WorkQueue};

/// Number every node that carries no [`WorkItem::display_order`], appending them after the highest
/// position already recorded, in topological order.
///
/// Idempotent: a stack whose nodes are all numbered comes out unchanged, so every mutator can call
/// it unconditionally as its first act. That is what makes a stack written before the field existed
/// self-healing — the *next* write, about whatever it is about, records a total reading order, and
/// [`WorkQueue::display_order`]'s topological fallback stops applying to it.
///
/// Topological order, not `nodes` array order: the array has never been ordered by anything, so
/// numbering from it would freeze an arbitrary sequence into the operator's view. Existing numbers
/// are never rewritten — a gap left by a delete is harmless in a sort key, and closing it would move
/// rows nobody touched.
pub fn assign_missing_display_order(stack: &mut WorkQueue) {
    let mut next = next_display_order(stack);
    for node_id in numbering_order(stack) {
        let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) else {
            continue;
        };
        if node.display_order.is_none() {
            node.display_order = Some(next);
            next = next.saturating_add(1);
        }
    }
}

/// The order the unnumbered nodes are numbered in: topological, with **declaration order** — the
/// position in `WorkQueue.nodes` — as the tie-break between nodes that are ready at the same time.
///
/// The tie-break is the whole reason this is not [`WorkQueue::topo_order`], whose
/// Kahn queue is seeded from a `BTreeMap` and so breaks ties by node id *lexicographically*: ten
/// independent nodes `n1…n10` come out `n1, n10, n2, …`. The web's `topoSortWorkItems` places every
/// ready node in declaration order, so that is the list a legacy plan was actually rendered as, and
/// the first number written must agree with it — otherwise the operator's first "Move up" swaps a
/// pair they never saw side by side and the list reshuffles under them.
fn numbering_order(stack: &WorkQueue) -> Vec<String> {
    let known: std::collections::HashSet<&str> =
        stack.nodes.iter().map(|n| n.node_id.as_str()).collect();
    let mut placed: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut remaining: Vec<&WorkItem> = stack.nodes.iter().collect();
    let mut ordered: Vec<String> = Vec::with_capacity(stack.nodes.len());

    while !remaining.is_empty() {
        let (ready, blocked): (Vec<&WorkItem>, Vec<&WorkItem>) =
            remaining.iter().partition(|node| {
                node.parents
                    .iter()
                    .all(|p| !known.contains(p.as_str()) || placed.contains(p.as_str()))
            });
        if ready.is_empty() {
            // A cycle: every remaining node waits on another. Declaration order is an order the
            // caller can render, which beats dropping rows or returning none at all.
            ordered.extend(blocked.iter().map(|node| node.node_id.clone()));
            break;
        }
        for node in &ready {
            placed.insert(node.node_id.as_str());
            ordered.push(node.node_id.clone());
        }
        remaining = blocked;
    }
    ordered
}

/// One past the highest position any node records, or `0` for a stack that records none.
pub fn next_display_order(stack: &WorkQueue) -> u32 {
    stack
        .nodes
        .iter()
        .filter_map(|node| node.display_order)
        .max()
        .map_or(0, |highest| highest.saturating_add(1))
}

/// Next free `"n<N>"` node id for a stack: one past the highest existing numeric suffix among
/// ids matching `n<digits>` (non-matching ids are ignored for this purpose), or `"n1"` for an
/// empty/all-non-matching stack. Uses the max, not the count, so a stack with a gap (e.g. `"n1"`,
/// `"n5"`) still assigns `"n6"` rather than colliding.
pub fn next_free_node_id(stack: &WorkQueue) -> String {
    let max = stack
        .nodes
        .iter()
        .filter_map(|n| n.node_id.strip_prefix('n')?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("n{}", max + 1)
}
