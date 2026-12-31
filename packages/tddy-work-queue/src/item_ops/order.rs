//! The one-step move of an item in the operator's reading order.

use tddy_changeset_api::api::changeset::WorkQueue;

use super::SessionWorkQueue;
use tddy_changeset_api::api::store::{read_session_stack, update_stack_atomic};
use tddy_work_queue_rules::numbering::assign_missing_display_order;

/// Move one node one position up or down the operator's reading order, swapping positions with the
/// neighbour it passes.
///
/// `direction` is `"up"` or `"down"`. Moving past either end is a **successful no-op**: the control
/// at the end of the list is inert, not wrong, and refusing would make the operator's click an error
/// they have to read.
///
/// Touches nothing but `display_order` — `parents` is the dependency graph and this is the reading
/// order, and the whole point of the field is that the two move independently. An unknown node id is
/// refused before anything is written.
pub fn move_work_item(
    session: &SessionWorkQueue<'_>,
    node_id: &str,
    direction: &str,
) -> Result<WorkQueue, String> {
    let session_dir = session.session_dir;
    const OP: &str = "move_work_item";

    let up = match direction {
        "up" => true,
        "down" => false,
        other => {
            return Err(format!(
                "{OP}: unknown direction '{other}' — expected 'up' or 'down'"
            ))
        }
    };

    let stack = tddy_changeset_api::api::store::read_session_stack(session.fs.clone(), session_dir)
        .map_err(|e| format!("{OP}: failed to read changeset: {e}"))?
        .unwrap_or_default();
    if stack.node(node_id).is_none() {
        return Err(format!("{OP}: node '{node_id}' not found"));
    }

    update_stack_atomic(session.fs.clone(), session_dir, |stack| {
        assign_missing_display_order(stack);
        swap_with_neighbour(stack, node_id, up);
    })
    .map_err(|e| format!("{OP}: failed to write stack: {e}"))?;

    read_session_stack(session.fs.clone(), session_dir)
        .map_err(|e| format!("{OP}: failed to reload stack: {e}"))
        .map(Option::unwrap_or_default)
}

/// Swap `node_id`'s position with the row above (`up`) or below it, or leave the stack alone when
/// there is no such row. Every node is numbered by the time this runs.
fn swap_with_neighbour(stack: &mut WorkQueue, node_id: &str, up: bool) {
    let order = stack.display_order();
    let Some(position) = order.iter().position(|id| id == node_id) else {
        return;
    };
    // `get` answers `None` past either end, which is the no-op the control at the edge of the list
    // relies on.
    let neighbour_index = if up {
        position.checked_sub(1)
    } else {
        position.checked_add(1)
    };
    let Some(neighbour) = neighbour_index.and_then(|index| order.get(index)).cloned() else {
        return;
    };

    let position_of = |id: &str| stack.node(id).and_then(|node| node.display_order);
    let (Some(moved), Some(displaced)) = (position_of(node_id), position_of(&neighbour)) else {
        return;
    };
    for node in &mut stack.nodes {
        if node.node_id == node_id {
            node.display_order = Some(displaced);
        } else if node.node_id == neighbour {
            node.display_order = Some(moved);
        }
    }
}
