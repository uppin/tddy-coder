//! The operator prompts that follow a successful workflow run (GitHub PR, session worktree).

use std::path::Path;
use std::sync::mpsc;
use std::sync::Arc;

use crate::{read_changeset_on, write_changeset_atomic_on, GithubPrStatus};

use super::WorkflowEvent;

/// After the engine reports success, optionally run post-workflow operator prompts (GitHub PR, worktree)
/// before [`WorkflowEvent::WorkflowComplete`]. Persists answers to `changeset.yaml`.
pub(super) fn run_post_workflow_elicitation_rounds(
    fs: &Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    event_tx: &mpsc::Sender<WorkflowEvent>,
    answer_rx: &mpsc::Receiver<String>,
) -> Result<(), ()> {
    use crate::post_workflow::{
        github_pr_operator_question, post_workflow_github_pr_operator_elicitation_pending,
        post_workflow_session_worktree_elicitation_pending, session_worktree_removal_question,
        GITHUB_PR_OPERATOR_LABEL_YES, SESSION_WORKTREE_LABEL_YES,
    };

    let mut cs = match read_changeset_on(&**fs, session_dir) {
        Ok(c) => c,
        Err(e) => {
            log::debug!(
                target: "tddy_core::presenter::workflow_runner",
                "post-workflow elicitation: skip — read_changeset: {e}"
            );
            return Ok(());
        }
    };

    let mut user_consented_github_pr = false;

    if post_workflow_github_pr_operator_elicitation_pending(cs.workflow.as_ref()) {
        let _ = event_tx.send(WorkflowEvent::ClarificationNeeded {
            questions: vec![github_pr_operator_question()],
        });
        let answers = answer_rx.recv().map_err(|_| ())?;
        let first = answers.lines().next().unwrap_or("").trim();
        user_consented_github_pr = first == GITHUB_PR_OPERATOR_LABEL_YES;

        let wf = cs.workflow.get_or_insert_with(Default::default);
        wf.github_pr_status = Some(GithubPrStatus {
            phase: if user_consented_github_pr {
                "in_progress".into()
            } else {
                "skipped_no_pr".into()
            },
            url: None,
            error: None,
        });
        if let Err(e) = write_changeset_atomic_on(&**fs, session_dir, &cs) {
            log::warn!(
                target: "tddy_core::presenter::workflow_runner",
                "post-workflow: persist github_pr_status failed: {e}"
            );
        }
    } else if let Some(wf) = &cs.workflow {
        if let Some(st) = &wf.github_pr_status {
            let p = st.phase.as_str();
            user_consented_github_pr = !p.is_empty() && p != "skipped_no_pr" && p != "failed";
        }
    }

    if post_workflow_session_worktree_elicitation_pending(
        cs.workflow.as_ref(),
        user_consented_github_pr,
    ) {
        let _ = event_tx.send(WorkflowEvent::ClarificationNeeded {
            questions: vec![session_worktree_removal_question()],
        });
        let answers = answer_rx.recv().map_err(|_| ())?;
        let first = answers.lines().next().unwrap_or("").trim();
        let remove = first == SESSION_WORKTREE_LABEL_YES;
        let wf = cs.workflow.get_or_insert_with(Default::default);
        wf.operator_remove_session_worktree = Some(remove);
        if let Err(e) = write_changeset_atomic_on(&**fs, session_dir, &cs) {
            log::warn!(
                target: "tddy_core::presenter::workflow_runner",
                "post-workflow: persist operator_remove_session_worktree failed: {e}"
            );
        }
    }

    Ok(())
}
