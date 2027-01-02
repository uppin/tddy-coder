use crate::work_item_link_tools::WORK_ITEM_ASSIGN_PR;
use crate::work_item_link_tools::WORK_ITEM_LINK_SESSION;
use crate::work_item_link_tools::WORK_ITEM_UNASSIGN_PR;
use crate::work_item_link_tools::WORK_ITEM_UNLINK_SESSION;
use crate::work_queue_limits_tools::{LimitsArgs, WORK_QUEUE_SET_LIMITS};
use crate::work_queue_lineage_tools::WORK_QUEUE_GRAPH;
use crate::work_queue_lineage_tools::WORK_QUEUE_SET_DEPENDENCIES;
use crate::work_queue_waves_tools::WORK_QUEUE_WAVES;
use tddy_tool_engine_session_tools::work_item_annotation_tools::WORK_ITEM_CLEAR_BADGE;
use tddy_tool_engine_session_tools::work_item_annotation_tools::WORK_ITEM_SET_BADGE;
use tddy_tool_engine_session_tools::work_item_annotation_tools::WORK_ITEM_SET_LABELS;

use serde::Deserialize;

use super::WorkQueueOp;
use super::{
    PR_ADD_PLANNED, PR_ADOPT, PR_COMMENTS, PR_DELETE_PLANNED, PR_READ, PR_SEARCH, PR_SET_STATUS,
    PR_STACK_STATUS, PR_UPDATE_PLANNED,
};

use super::PrAddress;

/// Every argument any stack tool takes; each tool reads the ones it names and refuses the missing
/// ones it requires ([`required`]).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct StackToolArgs {
    pub(crate) queue_id: Option<String>,
    pub(crate) node_id: Option<String>,
    pub(crate) item_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) session_daemon_instance_id: Option<String>,
    pub(crate) labels: Vec<String>,
    pub(crate) key: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) tone: Option<String>,
    pub(crate) needs: Option<Vec<String>>,
    pub(crate) pull_number: Option<u64>,
    pub(crate) include_files: bool,
    pub(crate) query: Option<String>,
    pub(crate) state: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) base: Option<String>,
    pub(crate) limit: u32,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) branch_suggestion: Option<String>,
    pub(crate) parents: Vec<String>,
    pub(crate) sync_pr: bool,
    /// `work_item_ask_operator`'s question: its options, recommendation and rationale.
    pub(crate) question: Option<String>,
    pub(crate) options: Vec<crate::work_item_decision_tools::QuestionOptionArg>,
    pub(crate) recommendation: Option<String>,
    pub(crate) rationale: Option<String>,
    /// `work_item_report`'s status line and badges (its note is `note`).
    pub(crate) status: Option<String>,
    pub(crate) badges: Vec<crate::work_item_report_tools::ReportBadgeArg>,
    /// `work_item_open_pr`'s PR text and whether it opens as a draft (default: yes).
    pub(crate) body: Option<String>,
    pub(crate) draft: Option<bool>,
    pub(crate) kind: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) wave: Option<u32>,
    pub(crate) skip_review: bool,
    pub(crate) merge_method: Option<String>,
    pub(crate) basename: Option<String>,
    pub(crate) artifact_relative_path: Option<String>,
    pub(crate) repo_file_path: Option<String>,
    pub(crate) upload_relative_path: Option<String>,
    pub(crate) source_session_id: Option<String>,
    /// `#pr-groups` 1/5: the group tools' arguments.
    pub(crate) group_id: Option<String>,
    pub(crate) stack_number: Option<u64>,
    pub(crate) stack_numbers: Vec<u64>,
    pub(crate) pull_numbers: Vec<u64>,
    /// `"free"` or a stack index.
    pub(crate) into: Option<serde_json::Value>,
    pub(crate) position: Option<usize>,
    /// `#pr-groups` 5/5: the group session spawn's arguments.
    pub(crate) session_type: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) prompt: Option<String>,
    /// `#queue-truth` 6/12: `work_queue_set_limits`' arguments.
    pub(crate) ci_slots: Option<u32>,
    pub(crate) lane_cap: Option<u32>,
    pub(crate) disk_floor_gib: Option<u64>,
}

/// The state a `work_pr_search` that expressed no preference is run with: the PRs still in play.
const DEFAULT_SEARCH_STATE: &str = "open";

/// `value`, or the refusal naming the argument `tool_name` requires.
fn required<T>(tool_name: &str, value: Option<T>, argument: &str) -> Result<T, String> {
    value.ok_or_else(|| format!("{tool_name}: invalid arguments: missing field `{argument}`"))
}

/// The pull request a read names: exactly one of `node_id` and `pull_number`.
fn pr_address_of(tool_name: &str, args: &StackToolArgs) -> Result<PrAddress, String> {
    match (&args.node_id, args.pull_number) {
        (Some(node_id), None) => Ok(PrAddress::Node(node_id.clone())),
        (None, Some(number)) => Ok(PrAddress::Number(number)),
        _ => Err(format!(
            "{tool_name}: name exactly one of node_id and pull_number — naming neither or both is \
             rejected"
        )),
    }
}

/// The operation `tool_name` asks for, its arguments checked. The two project-level tools are not
/// operations on a stack and are answered by [`run`] itself.
pub(crate) fn work_queue_op_of(
    tool_name: &str,
    args: StackToolArgs,
) -> Result<WorkQueueOp, String> {
    Ok(match tool_name {
        PR_STACK_STATUS => WorkQueueOp::Status,
        PR_READ => WorkQueueOp::ReadPr {
            pr: pr_address_of(tool_name, &args)?,
            include_files: args.include_files,
        },
        PR_COMMENTS => WorkQueueOp::PrComments {
            pr: pr_address_of(tool_name, &args)?,
        },
        PR_SEARCH => WorkQueueOp::SearchPrs {
            query: args.query,
            state: args
                .state
                .unwrap_or_else(|| DEFAULT_SEARCH_STATE.to_string()),
            author: args.author,
            base: args.base,
            limit: args.limit,
        },
        PR_ADD_PLANNED => WorkQueueOp::AddPlanned {
            title: required(tool_name, args.title, "title")?,
            description: required(tool_name, args.description, "description")?,
            branch_suggestion: args.branch_suggestion,
            parents: args.parents,
        },
        PR_UPDATE_PLANNED => WorkQueueOp::UpdatePlanned {
            node_id: required(tool_name, args.node_id, "node_id")?,
            title: args.title,
            description: args.description,
            branch_suggestion: args.branch_suggestion,
            sync_pr: args.sync_pr,
        },
        PR_DELETE_PLANNED => WorkQueueOp::DeletePlanned {
            node_id: required(tool_name, args.node_id, "node_id")?,
        },
        PR_SET_STATUS => WorkQueueOp::SetStatus {
            node_id: required(tool_name, args.node_id, "node_id")?,
            kind: required(tool_name, args.kind, "kind")?,
            note: args.note,
        },
        PR_ADOPT => WorkQueueOp::Adopt {
            pull_number: required(tool_name, args.pull_number, "pull_number")?,
            parents: args.parents,
        },
        WORK_ITEM_ASSIGN_PR => WorkQueueOp::AssignPr {
            item_id: required(tool_name, args.item_id, "item_id")?,
            pull_number: required(tool_name, args.pull_number, "pull_number")?,
        },
        crate::work_item_open_pr_tools::WORK_ITEM_OPEN_PR => WorkQueueOp::OpenPr {
            item_id: required(tool_name, args.item_id, "item_id")?,
            base: args.base,
            title: args.title,
            body: args.body,
            draft: args.draft.unwrap_or(true),
        },
        crate::work_item_decision_tools::WORK_ITEM_ASK_OPERATOR => WorkQueueOp::AskOperator {
            item_id: required(tool_name, args.item_id, "item_id")?,
            question: required(tool_name, args.question, "question")?,
            options: args.options,
            recommendation: args.recommendation,
            rationale: args.rationale.unwrap_or_default(),
        },
        crate::work_item_decision_tools::WORK_ITEM_WITHDRAW_QUESTION => {
            WorkQueueOp::WithdrawQuestion {
                item_id: required(tool_name, args.item_id, "item_id")?,
            }
        }
        crate::work_item_report_tools::WORK_ITEM_REPORT => WorkQueueOp::Report {
            item_id: required(tool_name, args.item_id, "item_id")?,
            status: args.status,
            note: args.note,
            badges: args.badges,
        },
        WORK_ITEM_UNASSIGN_PR => WorkQueueOp::UnassignPr {
            item_id: required(tool_name, args.item_id, "item_id")?,
        },
        WORK_ITEM_LINK_SESSION => WorkQueueOp::LinkSession {
            item_id: required(tool_name, args.item_id, "item_id")?,
            session_id: required(tool_name, args.session_id, "session_id")?,
            daemon_instance_id: args.session_daemon_instance_id.unwrap_or_default(),
        },
        WORK_ITEM_UNLINK_SESSION => WorkQueueOp::UnlinkSession {
            item_id: required(tool_name, args.item_id, "item_id")?,
            session_id: required(tool_name, args.session_id, "session_id")?,
        },
        WORK_ITEM_SET_LABELS => WorkQueueOp::SetLabels {
            item_id: required(tool_name, args.item_id, "item_id")?,
            labels: args.labels,
        },
        WORK_ITEM_SET_BADGE => WorkQueueOp::SetBadge {
            item_id: required(tool_name, args.item_id, "item_id")?,
            key: required(tool_name, args.key, "key")?,
            text: required(tool_name, args.text, "text")?,
            tone: required(tool_name, args.tone, "tone")?,
        },
        WORK_ITEM_CLEAR_BADGE => WorkQueueOp::ClearBadge {
            item_id: required(tool_name, args.item_id, "item_id")?,
            key: required(tool_name, args.key, "key")?,
        },
        WORK_QUEUE_SET_DEPENDENCIES => WorkQueueOp::SetDependencies {
            item_id: required(tool_name, args.item_id, "item_id")?,
            needs: required(tool_name, args.needs, "needs")?,
        },
        WORK_QUEUE_GRAPH => WorkQueueOp::Graph,
        WORK_QUEUE_WAVES => WorkQueueOp::Waves,
        WORK_QUEUE_SET_LIMITS => WorkQueueOp::SetLimits(LimitsArgs {
            ci_slots: args.ci_slots,
            lane_cap: args.lane_cap,
            disk_floor_gib: args.disk_floor_gib,
        }),
        tddy_tool_engine_session_tools::work_item_commit_flow_tools::WORK_ITEM_INBOX => {
            WorkQueueOp::Inbox {
                item_id: required(tool_name, args.item_id, "item_id")?,
            }
        }
        tddy_tool_engine_session_tools::work_item_commit_flow_tools::WORK_ITEM_OUTBOX => {
            WorkQueueOp::Outbox {
                item_id: required(tool_name, args.item_id, "item_id")?,
            }
        }
        crate::work_queue_schedule_tools::WORK_ITEM_SCHEDULE => WorkQueueOp::Schedule {
            item_id: required(tool_name, args.item_id, "item_id")?,
            kind: required(tool_name, args.kind, "kind")?,
            skip_review: args.skip_review,
            merge_method: crate::work_item_git_tools::merge_method_of(
                tool_name,
                args.merge_method.as_deref(),
            )?,
        },
        crate::work_queue_schedule_tools::WORK_QUEUE_SCHEDULE_WAVE => WorkQueueOp::ScheduleWave {
            wave: required(tool_name, args.wave, "wave")?,
            skip_review: args.skip_review,
            merge_method: crate::work_item_git_tools::merge_method_of(
                tool_name,
                args.merge_method.as_deref(),
            )?,
        },
        crate::work_queue_schedule_tools::WORK_ITEM_UNSCHEDULE => WorkQueueOp::Unschedule {
            item_id: required(tool_name, args.item_id, "item_id")?,
        },
        crate::work_queue_schedule_tools::WORK_QUEUE_SCHEDULES => WorkQueueOp::Schedules,
        crate::work_item_file_tools::WORK_ITEM_ATTACH_FILE => {
            let sources = [
                args.upload_relative_path.is_some(),
                args.artifact_relative_path.is_some(),
                args.repo_file_path.is_some(),
            ];
            let named = sources.into_iter().filter(|named| *named).count();
            if named != 1 {
                return Err(format!(
                    "{tool_name}: name exactly one of upload_relative_path, \
                     artifact_relative_path and repo_file_path"
                ));
            }
            // An empty session id is "the queue owner's own session", exactly as the proto arm
            // reads it — never a session whose id is the empty string.
            let source_session_id = args
                .source_session_id
                .as_deref()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string);
            if source_session_id.is_some() && args.repo_file_path.is_some() {
                return Err(format!(
                    "{tool_name}: source_session_id names no repository file — a repo_file_path \
                     belongs to the project, not to a session; use upload_relative_path or \
                     artifact_relative_path with it"
                ));
            }
            let source = if let Some(relative_path) = args.upload_relative_path {
                super::FileSource::SessionFile {
                    session_id: source_session_id,
                    scope: super::SessionFileScope::Upload,
                    relative_path,
                }
            } else if let Some(relative_path) = args.artifact_relative_path {
                match source_session_id {
                    Some(session_id) => super::FileSource::SessionFile {
                        session_id: Some(session_id),
                        scope: super::SessionFileScope::Artifact,
                        relative_path,
                    },
                    // The owner's own artifacts keep the plain arm, which predates sessions
                    // lending files and reads the same bytes.
                    None => super::FileSource::ArtifactRelativePath(relative_path),
                }
            } else {
                super::FileSource::RepoFilePath(
                    args.repo_file_path.expect("exactly one source is named"),
                )
            };
            WorkQueueOp::AttachFile {
                item_id: required(tool_name, args.item_id, "item_id")?,
                basename: required(tool_name, args.basename, "basename")?,
                source,
            }
        }
        crate::work_item_file_tools::WORK_ITEM_DETACH_FILE => WorkQueueOp::DetachFile {
            item_id: required(tool_name, args.item_id, "item_id")?,
            basename: required(tool_name, args.basename, "basename")?,
        },
        crate::work_item_file_tools::WORK_ITEM_LIST_FILES => WorkQueueOp::ListFiles {
            item_id: required(tool_name, args.item_id, "item_id")?,
        },
        group_tool if crate::work_group_tools::is_work_group_tool(group_tool) => {
            WorkQueueOp::Group(crate::work_group_tools::work_group_op_of(
                group_tool, &args,
            )?)
        }
        other => return Err(format!("unknown stack tool: {other}")),
    })
}
