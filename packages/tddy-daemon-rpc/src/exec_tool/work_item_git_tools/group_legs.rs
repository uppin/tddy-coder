//! The group-session legs on the daemon (`#pr-groups` 5/5), beside the node legs
//! ([`super::item_git_legs`]) and the blocking git work ([`super::git_work`]).
//!
//! - `work_group_spawn_session` — the queue owner's: it starts the group's one session on the
//!   first unmerged member's branch through the daemon's start path ([`GroupSessionStarts`]),
//!   records it as the group's `session_id`, and refuses a group with a live session, with no
//!   unmerged member, or whose first member's worktree a live member session holds.
//! - `work_group_member_worktree` — the session the group records alone (the access rule is
//!   [`tddy_tool_engine::work_group_session_tools::member_worktree_branch`], nothing else): it
//!   answers the member's existing worktree or creates one behind the free-space gate
//!   ([`WorktreeFreeSpace`], [`tddy_worktree_service::filesystem_space::LOW_FREE_SPACE_BYTES`]).
//!
//! Both run their git and disk work blocking, like [`super::git_work::run_git_work`].
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Work item groups.
//! PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-session.md.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_git::{add_worktree_for_existing_branch, worktree_path_for_branch};
use tddy_projects::project_storage::find_project;
use tddy_tool_engine::project_home_tools::ProjectHomePort;
use tddy_tool_engine::start_ledger::{StartHandle, StartLedgerRecord, StartState};
use tddy_tool_engine::start_session_args::StartSessionArgs;
use tddy_tool_engine::work_group_session_tools::{
    disk_allows_a_worktree, member_worktree_branch, MemberWorktreeRefusal,
    WORK_GROUP_MEMBER_WORKTREE,
};
use tddy_tool_engine::work_group_tools::WORK_GROUP_SPAWN_SESSION;
use tddy_tool_engine::work_queue_tools::{addressed_stack_id, WorkQueueCaller, WorkQueueToolPort};
use tddy_work_queue::group_session::group_session_brief;
use tddy_worktree_service::filesystem_space::{local_filesystem_space, LOW_FREE_SPACE_BYTES};
use tddy_worktree_service::session_target::TargetRecord;

use crate::exec_tool::project_home::DaemonProjectHome;

use super::{git_work, DaemonStackGitTools};

/// How the spawn leg starts the group's session and reads its start: the daemon's start path,
/// late-bound ([`crate::families::RpcHandlers::attach_group_session_start`]) so a suite records the
/// [`StartSessionArgs`] instead of starting a real session.
#[async_trait]
pub trait GroupSessionStarts: Send + Sync {
    /// Begin the session `args` ask for in `project_id`, `home_session_id` its orchestrator.
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle>;

    /// The record of `start_id`, a start `home_session_id` asked for.
    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord>;
}

/// The daemon's own start path: the project-home port of the caller's home, whose session start
/// runs as the caller and records the start in its ledger.
pub(super) struct HomeGroupSessionStarts {
    pub(super) home: DaemonProjectHome,
}

#[async_trait]
impl GroupSessionStarts for HomeGroupSessionStarts {
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        self.home
            .start_session(project_id, home_session_id, args)
            .await
    }

    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord> {
        self.home.get_session_start(home_session_id, start_id).await
    }
}

/// How the member-worktree leg reads the free space where the worktrees live, late-bound
/// ([`crate::families::RpcHandlers::attach_worktree_free_space`]) so a suite answers a fixed
/// reading instead of the host's `df`.
pub trait WorktreeFreeSpace: Send + Sync {
    /// The free bytes of the filesystem holding `path`; `None` when it cannot be measured.
    fn free_bytes(&self, path: &Path) -> Option<u64>;
}

/// The host's own measurement: `df -Pk` where the worktrees live — the same measurement the
/// Worktrees screen and the size calculator quote.
pub(super) struct DfWorktreeFreeSpace;

impl WorktreeFreeSpace for DfWorktreeFreeSpace {
    fn free_bytes(&self, path: &Path) -> Option<u64> {
        // The `.worktrees` directory lives inside the repository, so one filesystem holds both;
        // the repository root is the path that exists before the first worktree is created.
        local_filesystem_space(path).map(|space| space.free_bytes)
    }
}

/// The two group-session tools' arguments, as the daemon legs read them. `group_id` (and, for the
/// member-worktree tool, `item_id`) is required; `queue_id` falls back to the caller's own queue.
pub(crate) struct GroupSessionToolArgs {
    pub(crate) queue_id: Option<String>,
    pub(crate) group_id: String,
    pub(crate) item_id: Option<String>,
    pub(crate) session_type: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) prompt: Option<String>,
}

/// The group-session arguments `args_json` carries for `tool`, or the refusal naming what is
/// missing.
pub(super) fn group_session_tool_args_of(
    tool: &str,
    args_json: &str,
) -> Result<GroupSessionToolArgs, tddy_rpc::Status> {
    let args: Value = if args_json.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(args_json).map_err(|e| {
            tddy_rpc::Status::invalid_argument(format!("{tool}: invalid arguments: {e}"))
        })?
    };
    let string = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
    };
    let required = |key: &str| {
        string(key).ok_or_else(|| {
            tddy_rpc::Status::invalid_argument(format!(
                "{tool}: invalid arguments: missing field `{key}`"
            ))
        })
    };
    Ok(GroupSessionToolArgs {
        queue_id: string("queue_id"),
        group_id: required("group_id")?,
        item_id: if tool == WORK_GROUP_MEMBER_WORKTREE {
            Some(required("item_id")?)
        } else {
            string("item_id")
        },
        session_type: string("session_type"),
        model: string("model"),
        prompt: string("prompt"),
    })
}

/// Run one of the two group-session tools for `caller` on `port`, answering the tool's JSON or why
/// it was refused.
pub(super) async fn execute_group_session_tool(
    port: &DaemonStackGitTools,
    caller: &WorkQueueCaller,
    tool: &str,
    args: &GroupSessionToolArgs,
) -> Result<Value, String> {
    let queue_id = match addressed_stack_id(caller, tool, args.queue_id.as_deref()) {
        Err(why) => return Err(format!("{tool}: {why}")),
        Ok(Some(queue_id)) => queue_id,
        Ok(None) => return Err(format!("{tool}: names no work queue")),
    };
    match tool {
        WORK_GROUP_SPAWN_SESSION => {
            port.work_group_spawn_session(
                caller,
                &queue_id,
                &args.group_id,
                args.session_type.clone(),
                args.model.clone(),
                args.prompt.clone(),
            )
            .await
        }
        WORK_GROUP_MEMBER_WORKTREE => {
            let item_id = args
                .item_id
                .as_deref()
                .expect("the member-worktree tool's arguments require item_id");
            port.work_group_member_worktree(caller, &queue_id, &args.group_id, item_id)
                .await
        }
        other => Err(format!("{other} is not a group-session tool")),
    }
}

impl DaemonStackGitTools {
    /// `work_group_spawn_session`: start the group's one session on its first unmerged member's
    /// branch and record it as the group's session.
    pub(crate) async fn work_group_spawn_session(
        &self,
        caller: &WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
        session_type: Option<String>,
        model: Option<String>,
        prompt: Option<String>,
    ) -> Result<Value, String> {
        let refused = |why: String| format!("work_group_spawn_session: {why}");
        let queue = self
            .store
            .read(&caller.project_id, queue_id)
            .map_err(|e| refused(e.to_string()))?
            .stack;
        let group = queue
            .node(group_id)
            .filter(|node| node.is_group())
            .ok_or_else(|| {
                refused(format!(
                    "item '{group_id}' is not a group of work queue {queue_id}"
                ))
            })?;
        let member_id = tddy_work_queue::group_session::first_unmerged_member(&queue, group_id)
            .ok_or_else(|| {
                refused(format!(
                    "every member of group '{group_id}' has merged (or none has a branch) — \
                     there is no member to start its session on"
                ))
            })?;
        let records = self
            .home
            .target_records()
            .await
            .map_err(|e| refused(format!("{e:#}")))?;
        let live_group_session = group.session_id.clone().filter(|session_id| {
            records
                .iter()
                .any(|record| record.session_id == *session_id && record.is_active)
        });
        if let Some(live) = live_group_session {
            return Err(refused(format!(
                "group '{group_id}' already has the live session {live} — stop it before starting another"
            )));
        }
        // The project's trunk and the first member's branch and worktree: a project read and git,
        // blocking, like every git step.
        let caller_session_id = caller.session_id.clone();
        let projects_dir = self.projects_dir.clone();
        let project_id = caller.project_id.clone();
        let queue_for_git = queue.clone();
        let group_id_for_git = group_id.to_string();
        let (trunk, branch, holder) = tokio::task::spawn_blocking(move || {
            let project = find_project(&projects_dir, &project_id)
                .map_err(|e| format!("project {project_id} could not be read: {e:#}"))?
                .ok_or_else(|| format!("project {project_id} is not registered on this host"))?;
            let trunk = git_work::project_default_branch(&projects_dir, &project);
            let member = tddy_work_queue::group_session::brief_members(
                &queue_for_git,
                &group_id_for_git,
                &trunk,
            )
            .into_iter()
            .find(|member| member.item_id == member_id)
            .and_then(|member| member.branch)
            .ok_or_else(|| {
                format!(
                    "work_group_spawn_session: member '{member_id}' records no branch, though it \
                     was the first unmerged member"
                )
            })?;
            let repo_root = PathBuf::from(&project.main_repo_path);
            let holder = the_branchs_worktree(&repo_root, &member).and_then(|worktree| {
                live_holder_of(&records, &caller_session_id, &worktree)
                    .map(|session_id| (session_id, worktree))
            });
            Ok((trunk, member, holder))
        })
        .await
        .map_err(|e| refused(format!("the spawn's git reads failed to finish: {e}")))?
        .map_err(&refused)?;
        if let Some((session_id, worktree)) = holder {
            return Err(refused(format!(
                "the worktree at {} for branch '{branch}' — the one the group session would adopt — \
                 is held by the live session {session_id}",
                worktree.display()
            )));
        }
        // The caller's own type and model are the defaults, as `work_item_spawn_session` does.
        let caller_dir = tddy_core::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            &caller.session_id,
        );
        let caller_meta = tddy_core::read_session_metadata(&caller_dir).ok();
        let session_type = session_type
            .or_else(|| {
                caller_meta
                    .as_ref()
                    .and_then(|meta| meta.session_type.clone())
            })
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                "work_group_spawn_session: no session_type named and the caller records none"
                    .to_string()
            })?;
        let model = model
            .or_else(|| caller_meta.as_ref().and_then(|meta| meta.model.clone()))
            .unwrap_or_default();
        let brief =
            group_session_brief(&queue, group_id, &trunk, prompt.as_deref()).map_err(&refused)?;
        let args = StartSessionArgs {
            session_type,
            model,
            work_queue_parent: caller.session_id.clone(),
            work_queue_parent_daemon_instance_id: self.stacks.daemon_instance_id(),
            work_item_id: group_id.to_string(),
            branch_worktree_intent: "work_on_selected_branch".to_string(),
            selected_branch_to_work_on: branch,
            initial_prompt: brief,
            ..StartSessionArgs::default()
        };
        let handle = self
            .group_session_start
            .start_session(&caller.project_id, &caller.session_id, args)
            .await
            .map_err(|e| refused(format!("{e:#}")))?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
        let child = loop {
            let started = self
                .group_session_start
                .get_session_start(&caller.session_id, &handle.start_id)
                .await
                .map_err(|e| refused(format!("{e:#}")))?;
            match started.state {
                StartState::Succeeded => {
                    break started.session_id.ok_or_else(|| {
                        refused("the start succeeded without naming its session".to_string())
                    })?;
                }
                StartState::Failed | StartState::Cancelled => {
                    return Err(refused(format!(
                        "starting group '{group_id}' failed: {}",
                        started
                            .error
                            .as_deref()
                            .unwrap_or("the start did not succeed")
                    )));
                }
                StartState::Running => {
                    if tokio::time::Instant::now() >= deadline {
                        return Err(refused(format!(
                            "starting group '{group_id}' did not finish within 120s"
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        };
        // The group records its session the field a member does, so the session is addressed by
        // the queue and offered the group-session tools alone.
        self.store
            .update(&caller.project_id, queue_id, |stack| {
                if let Some(node) = stack.nodes.iter_mut().find(|node| node.node_id == group_id) {
                    node.session_id = Some(child.clone());
                }
            })
            .map_err(|e| refused(format!("recording the session on the group: {e}")))?;
        Ok(json!({ "session_id": child, "group_id": group_id }))
    }

    /// `work_group_member_worktree`: the member's worktree, reused or created, behind the holder
    /// and free-space checks. The access rule is the tool engine's [`member_worktree_branch`],
    /// served first — the queue's owner is not served this tool.
    pub(crate) async fn work_group_member_worktree(
        &self,
        caller: &WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
        item_id: &str,
    ) -> Result<Value, String> {
        let records = self
            .home
            .target_records()
            .await
            .map_err(|e| format!("work_group_member_worktree: {e:#}"))?;
        let env = MemberWorktreeEnv {
            store: self.store.clone(),
            projects_dir: self.projects_dir.clone(),
            project_id: caller.project_id.clone(),
            queue_id: queue_id.to_string(),
            group_id: group_id.to_string(),
            item_id: item_id.to_string(),
            caller_session_id: caller.session_id.clone(),
            records,
            free_space: Arc::clone(&self.worktree_free_space),
        };
        tokio::task::spawn_blocking(move || run_member_worktree(&env))
            .await
            .map_err(|e| {
                format!("work_group_member_worktree: the worktree step failed to finish: {e}")
            })?
    }
}

/// What the blocking half of [`DaemonStackGitTools::work_group_member_worktree`] reads: the queue
/// and project on this host, the session records liveness is judged from, and the injected
/// free-space reading.
struct MemberWorktreeEnv {
    store: WorkQueueStore,
    projects_dir: PathBuf,
    project_id: String,
    queue_id: String,
    group_id: String,
    item_id: String,
    caller_session_id: String,
    records: Vec<TargetRecord>,
    free_space: Arc<dyn WorktreeFreeSpace>,
}

/// The blocking half of [`DaemonStackGitTools::work_group_member_worktree`]: the access rule, the
/// holder check, the disk gate, then reuse or creation — every store, git and disk access here is
/// synchronous.
fn run_member_worktree(env: &MemberWorktreeEnv) -> Result<Value, String> {
    let refused = |why: String| format!("work_group_member_worktree: {why}");
    let queue = env
        .store
        .read(&env.project_id, &env.queue_id)
        .map_err(|e| refused(e.to_string()))?
        .stack;
    let branch =
        member_worktree_branch(&queue, &env.caller_session_id, &env.group_id, &env.item_id)
            .map_err(|r| refused(refusal_of(&r)))?;
    let project = find_project(&env.projects_dir, &env.project_id)
        .map_err(|e| {
            refused(format!(
                "project {} could not be read: {e:#}",
                env.project_id
            ))
        })?
        .ok_or_else(|| {
            refused(format!(
                "project {} is not registered on this host",
                env.project_id
            ))
        })?;
    let repo_root = PathBuf::from(&project.main_repo_path);
    if let Some(existing) = the_branchs_worktree(&repo_root, &branch) {
        if let Some(session_id) = live_holder_of(&env.records, &env.caller_session_id, &existing) {
            return Err(refused(format!(
                "the worktree at {} for branch '{branch}' is held by the live session {session_id} \
                 — its session works there",
                existing.display()
            )));
        }
        return Ok(json!({
            "item_id": env.item_id,
            "branch": branch,
            "worktree": existing.to_string_lossy(),
        }));
    }
    // A worktree created on a nearly full disk dies mid-write; the floor is the daemon's own
    // low-space line, and the refusal names what is free and what is needed.
    let free = env.free_space.free_bytes(&repo_root).ok_or_else(|| {
        refused(format!(
            "the free disk space at {} could not be measured",
            repo_root.display()
        ))
    })?;
    disk_allows_a_worktree(free, LOW_FREE_SPACE_BYTES).map_err(&refused)?;
    let created =
        add_worktree_for_existing_branch(&repo_root, &worktree_name_for_branch(&branch), &branch)
            .map_err(&refused)?;
    Ok(json!({
        "item_id": env.item_id,
        "branch": branch,
        "worktree": created.to_string_lossy(),
    }))
}

/// The worktree `repo_root` already keeps for `branch` — one checked out **on** the branch, not
/// merely at the same commit: another session's worktree that happens to sit at the branch's tip
/// is not the member's to reuse (and its holder is not the branch's). `None` when there is none.
fn the_branchs_worktree(repo_root: &Path, branch: &str) -> Option<PathBuf> {
    let worktree = worktree_path_for_branch(repo_root, branch)?;
    (git_work::git(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .as_deref()
        == Some(branch))
    .then_some(worktree)
}

/// The worktree name a member's branch gets: the branch with its `/` separators flattened, so the
/// same member's second call resolves the same path through [`worktree_path_for_branch`]. A path
/// already taken by an unrelated worktree is `add_worktree_for_existing_branch`'s error, never a
/// renamed second guess.
fn worktree_name_for_branch(branch: &str) -> String {
    branch.replace('/', "-")
}

/// Why [`member_worktree_branch`] refused, as the tool says it.
fn refusal_of(refusal: &MemberWorktreeRefusal) -> String {
    match refusal {
        MemberWorktreeRefusal::NotTheGroupSession { group_id } => format!(
            "this session is not the session of group '{group_id}' — the tool is offered to the \
             session the group records, and to no other"
        ),
        MemberWorktreeRefusal::NotAMember { item_id, group_id } => {
            format!("item '{item_id}' is not a member of group '{group_id}'")
        }
        MemberWorktreeRefusal::Merged { item_id } => {
            format!("member '{item_id}' has merged (or closed) — there is nothing left to work on")
        }
        MemberWorktreeRefusal::NoBranch { item_id } => {
            format!("member '{item_id}' has no branch to put a worktree on yet")
        }
    }
}

/// The live session, other than `caller`, whose worktree is `path`; a dead session's record is
/// not a holder.
fn live_holder_of(records: &[TargetRecord], caller: &str, path: &Path) -> Option<String> {
    records
        .iter()
        .filter(|record| record.is_active && record.session_id != caller)
        .filter(|record| {
            record
                .worktree
                .as_deref()
                .is_some_and(|held| same_path(held, path))
        })
        .map(|record| record.session_id.clone())
        .next()
}

/// Whether two worktree paths are the same one: equal as written, or the same directory once
/// canonicalized — a record may keep the path a session was started with while git reports the
/// resolved one.
fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
