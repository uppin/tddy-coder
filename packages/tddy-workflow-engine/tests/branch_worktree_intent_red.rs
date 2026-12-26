//! Granular tests: workflow context merge and routing keys for branch/worktree intent (PRD).

use tddy_changeset::changeset::{
    merge_persisted_workflow_into_context, write_changeset_on, BranchWorktreeIntent, Changeset,
    ChangesetWorkflow,
};
use tddy_testing_commons::fs::temp_session_dir;
use tddy_workflow_engine::workflow::context::Context;

/// `merge_persisted_workflow_into_context` must call `Context::set_sync` for persisted intent so hooks read a single source of truth.
#[test]
fn merge_persisted_workflow_sets_branch_worktree_intent_context_key() {
    // Given
    let dir = temp_session_dir("bw-intent-red-ctx");
    let cs = Changeset {
        workflow: Some(ChangesetWorkflow {
            run_optional_step_x: Some(false),
            demo_options: vec![],
            tool_schema_id: Some("urn:tddy:tool/changeset-workflow".into()),
            branch_worktree_intent: Some(BranchWorktreeIntent::NewBranchFromBase),
            selected_integration_base_ref: Some("origin/main".into()),
            new_branch_name: Some("feature/x".into()),
            selected_branch_to_work_on: None,
            ..Default::default()
        }),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &dir, &cs).unwrap();
    let ctx = Context::new();

    // When
    merge_persisted_workflow_into_context(&tddy_fs_testing::DiskFs, &dir, &ctx).unwrap();

    // Then
    assert!(
        ctx.get_sync::<String>("branch_worktree_intent").is_some(),
        "merge must expose branch_worktree_intent on Context for resume hooks"
    );
}
