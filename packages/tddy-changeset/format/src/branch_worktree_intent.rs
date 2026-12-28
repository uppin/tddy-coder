//! Branch vs worktree intent: the persisted `changeset.yaml` → `workflow` intent's validation,
//! the value half of `branch_worktree_intent`. The plan resolution and the graph-context merge
//! — they name the graph — stay in the implementation (`tddy-changeset`), which re-exports this
//! module at the old path.

use super::changeset::{BranchWorktreeIntent, Changeset};

/// Validates required workflow fields when `branch_worktree_intent` is set.
pub fn validate_workflow_branch_intent(cs: &Changeset) -> Result<(), String> {
    let Some(ref wf) = cs.workflow else {
        return Ok(());
    };
    let Some(intent) = wf.branch_worktree_intent else {
        return Ok(());
    };
    match intent {
        BranchWorktreeIntent::NewBranchFromBase => {
            if wf
                .new_branch_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
            {
                return Err(
                    "workflow.new_branch_name is required when branch_worktree_intent is new_branch_from_base"
                        .to_string(),
                );
            }
            Ok(())
        }
        BranchWorktreeIntent::WorkOnSelectedBranch => {
            if wf
                .selected_branch_to_work_on
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
            {
                return Err(
                    "workflow.selected_branch_to_work_on is required when branch_worktree_intent is work_on_selected_branch"
                        .to_string(),
                );
            }
            Ok(())
        }
    }
}
