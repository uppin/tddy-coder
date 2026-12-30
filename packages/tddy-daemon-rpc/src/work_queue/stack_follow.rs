//! The daemon follows every group's registered GitHub stack (`#pr-groups` 4/5): one follower per
//! queue, subscribed to the inbox's stack events and holding a [`StackWatchGuard`] guard per followed
//! stack — the poll list the events feed cannot carry. On each stack event, and once when it
//! starts, a follower compares GitHub's member PRs with the group's and applies the difference
//! through the membership ops (`item_ops::group_stack_sync`), never editing the group directly:
//! an added PR is adopted as a member at its position (its item reused when one holds it), a
//! removed PR's member is detached and stays in the queue, the order follows GitHub's, and a stack
//! GitHub no longer has keeps its members and forgets its number. Each applied change is published
//! to the queue's owner as a `GroupStackChanged` activity and set as the group's `stack-sync`
//! badge. The follower ends when no group stack has a number.
//!
//! The background-writer pattern is [`super::schedule_watch`]: one follower per queue, subscribed
//! before its first pass so a change landing during it is not missed, re-attached at daemon start.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use serde_json::json;
use tddy_core::changeset::{BadgeTone, WorkQueue};
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_github::pr_api::{PrDetail, PrState};
use tddy_github::stacks::GithubStack;
use tddy_github_inbox_api::api::{
    EventKind, GithubInboxReads, InboxError, RepoSlug, StackWatchGuard,
};
use tddy_service::proto::work_queue::WorkQueueAddress;
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_session_activity::work_queue_activity::{Actor, WorkQueueChange};
use tddy_work_queue::item_ops::group_stack_sync::{
    apply_stack_change, followed_stacks, stack_change, stack_sync_badge_text, StackChange,
};
use tddy_work_queue::item_ops::groups::member_for_pull;
use tddy_work_queue::item_ops::item_annotations::{set_badge, WorkItemBadge};
use tddy_work_queue::item_ops::item_links;
use tddy_work_queue::item_ops::{adopt_pr_as_stack_node, AdoptedPrFacts};
use tddy_worktree_service::pull_request_view::PullRequestSite;
use tokio::sync::Notify;

use super::move_activity::{publish, MovedQueue};

/// The badge a group carries naming its last applied stack change (`#pr-groups` 4/5).
const STACK_SYNC_BADGE_KEY: &str = "stack-sync";

/// How a sync reads GitHub: a followed stack, and — for adopting an added PR — its detail.
#[async_trait]
pub(crate) trait StackFollowGithub: Send + Sync {
    /// Stack `number`, `None` when GitHub has no such stack any more.
    async fn stack(&self, number: u64) -> Result<Option<GithubStack>, String>;
    /// The pull request `number`, for adopting it as a new member.
    async fn pull(&self, number: u64) -> Result<PrDetail, String>;
}

/// The queue a follower follows, and what one sync of it needs.
#[derive(Clone)]
pub(crate) struct FollowedQueue {
    pub(crate) store: WorkQueueStore,
    pub(crate) project_id: String,
    /// The queue — its id is its owning session's.
    pub(crate) queue_id: String,
    pub(crate) os_user: String,
    /// Where an applied change is published for the queue's owner; `None` on a host with no bus.
    pub(crate) bus: Option<Arc<SessionNotificationBus>>,
    /// Who an applied change is published as.
    pub(crate) actor: Actor,
    /// The frame's now, as the inbox's stack cadence is anchored against it — the real clock in
    /// production, the test frame's in tests.
    pub(crate) now_ms: NowMs,
}

/// The clock a follower reads the frame's now from.
pub(crate) type NowMs = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The real clock, as the inbox's own row reads timestamp their fetches.
fn system_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the system clock is after the epoch")
        .as_millis() as u64
}

/// The production follower's clock.
pub(crate) fn real_now_ms() -> NowMs {
    Arc::new(system_now_ms)
}

/// A follower's queue and the inbox it follows its stacks through.
pub(crate) struct StackFollowInputs {
    pub(crate) queue: FollowedQueue,
    pub(crate) site: PullRequestSite,
}

/// One applied change, as the tool answers it and the activity carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppliedChange {
    pub(crate) stack_number: u64,
    pub(crate) added: Vec<u64>,
    pub(crate) removed: Vec<u64>,
    pub(crate) reordered: bool,
    pub(crate) gone: bool,
}

impl AppliedChange {
    /// The change as the tool's answer carries it.
    pub(crate) fn as_json(&self) -> serde_json::Value {
        json!({
            "stack_number": self.stack_number,
            "added": self.added,
            "removed": self.removed,
            "reordered": self.reordered,
            "gone": self.gone,
        })
    }

    fn of(change: &StackChange) -> Self {
        Self {
            stack_number: change.stack_number,
            added: change.added.iter().map(|(_, pull)| pull.number).collect(),
            removed: change.removed.clone(),
            reordered: change.reordered,
            gone: change.gone,
        }
    }
}

/// The one follower kept per queue while a group stack has a number, and the nudge a newly
/// registered stack gives the running one to re-scan.
fn followers() -> &'static Mutex<HashMap<String, Arc<Notify>>> {
    static FOLLOWERS: OnceLock<Mutex<HashMap<String, Arc<Notify>>>> = OnceLock::new();
    FOLLOWERS.get_or_init(Default::default)
}

fn follower_key(queue: &FollowedQueue) -> String {
    format!(
        "{}|{}|{}",
        queue.store.projects_dir().display(),
        queue.project_id,
        queue.queue_id
    )
}

/// Keep one follower on `inputs`' queue while a group stack has a number. `None` when one is
/// already following — it is nudged to re-scan, so a stack registered meanwhile is picked up;
/// `Some` of the new follower's handle, which completes when it stops.
pub(crate) fn ensure_follower(inputs: StackFollowInputs) -> Option<tokio::task::JoinHandle<()>> {
    let key = follower_key(&inputs.queue);
    let nudge = match followers()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key.clone())
    {
        std::collections::hash_map::Entry::Occupied(existing) => {
            existing.get().clone().notify_one();
            return None;
        }
        std::collections::hash_map::Entry::Vacant(slot) => {
            let nudge = Arc::new(Notify::new());
            slot.insert(Arc::clone(&nudge));
            nudge
        }
    };
    Some(tokio::spawn(async move {
        follow(&inputs, &key, nudge).await;
        followers()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key);
    }))
}

async fn follow(inputs: &StackFollowInputs, key: &str, nudge: Arc<Notify>) {
    let site = &inputs.site;
    // Subscribed before the first sync, so a change landing during it is not missed.
    let mut events = site.inbox.subscribe(&site.repo, &[EventKind::Stack]);
    let mut watches: HashMap<u64, StackWatchGuard> = HashMap::new();
    loop {
        let followed = followed_of(&inputs.queue).await;
        if followed.is_empty() {
            if !keep_following_after_all(&inputs.queue, key, &nudge) {
                return;
            }
            // A stack was registered while this decided to stop: re-derive from a fresh read.
            continue;
        }
        retake_watches(&mut watches, site, &followed, (inputs.queue.now_ms)());
        for group_id in followed
            .iter()
            .map(|(group, ..)| group.clone())
            .collect::<Vec<_>>()
        {
            let github = ThroughInbox {
                inbox: Arc::clone(&site.inbox),
                repo: site.repo.clone(),
            };
            if let Err(reason) = sync_group(&github, &inputs.queue, &group_id).await {
                log::warn!(
                    "the stack follower of {} could not follow group '{group_id}': {reason}",
                    inputs.queue.queue_id
                );
            }
        }
        tokio::select! {
            event = events.next() => {
                if event.is_none() {
                    return;
                }
            }
            _ = nudge.notified() => {}
        }
    }
}

/// Whether the queue still has a group stack to follow, decided together with the follower
/// registry so a stack registered while this follower stops is either seen here or gets a new
/// follower from its registering `ensure_follower` — never missed by both.
fn keep_following_after_all(queue: &FollowedQueue, key: &str, nudge: &Arc<Notify>) -> bool {
    let mut registry = followers().lock().unwrap_or_else(|e| e.into_inner());
    if followed_stacks_of(&queue.store, &queue.project_id, &queue.queue_id).is_empty() {
        registry.remove(key);
        return false;
    }
    registry
        .entry(key.to_string())
        .or_insert_with(|| Arc::clone(nudge));
    true
}

/// The queue's followed stacks — the numbered stacks of every group — read under the store's lock.
fn followed_stacks_of(
    store: &WorkQueueStore,
    project_id: &str,
    queue_id: &str,
) -> Vec<(String, usize, u64)> {
    store
        .read(project_id, queue_id)
        .map(|record| followed_stacks(&record.stack))
        .unwrap_or_else(|error| {
            log::warn!("the stack follower of {queue_id} found its queue unread: {error}");
            Vec::new()
        })
}

/// [`followed_stacks_of`] off the async path.
async fn followed_of(queue: &FollowedQueue) -> Vec<(String, usize, u64)> {
    let store = queue.store.clone();
    let (project_id, queue_id) = (queue.project_id.clone(), queue.queue_id.clone());
    tokio::task::spawn_blocking(move || followed_stacks_of(&store, &project_id, &queue_id))
        .await
        .unwrap_or_default()
}

/// Watch every followed stack; a watch whose stack is no longer followed is dropped, which takes
/// the stack off the inbox's poll list.
fn retake_watches(
    watches: &mut HashMap<u64, StackWatchGuard>,
    site: &PullRequestSite,
    followed: &[(String, usize, u64)],
    now_ms: u64,
) {
    let numbers: HashSet<u64> = followed.iter().map(|(_, _, number)| *number).collect();
    watches.retain(|number, _| numbers.contains(number));
    for number in numbers {
        watches
            .entry(number)
            .or_insert_with(|| site.inbox.watch_stack(&site.repo, number, now_ms));
    }
}

/// The inbox reads a sync's GitHub: a stack row's value, `None` when GitHub answered that the stack
/// is gone (404), and a PR's detail for adoption.
struct ThroughInbox {
    inbox: Arc<dyn GithubInboxReads>,
    repo: RepoSlug,
}

#[async_trait]
impl StackFollowGithub for ThroughInbox {
    async fn stack(&self, number: u64) -> Result<Option<GithubStack>, String> {
        match self.inbox.stack(&self.repo, number).await {
            Ok(cached) => Ok(Some(cached.value)),
            Err(InboxError::NotFound) => Ok(None),
            Err(error) => Err(format!("{error:?}")),
        }
    }

    async fn pull(&self, number: u64) -> Result<PrDetail, String> {
        self.inbox
            .pr(&self.repo, number)
            .await
            .map(|cached| cached.value)
            .map_err(|error| format!("{error:?}"))
    }
}

/// Sync every followed stack of `group_id` now: diff each against `github`, apply the difference
/// through the membership ops, set the `stack-sync` badge and publish a `GroupStackChanged`
/// activity — answering each applied change. A stack whose read fails is refused, never treated as
/// gone; a stack that is unchanged applies nothing.
pub(crate) async fn sync_group(
    github: &dyn StackFollowGithub,
    queue: &FollowedQueue,
    group_id: &str,
) -> Result<Vec<AppliedChange>, String> {
    let numbered = numbered_stacks_of(queue, group_id).await?;
    if numbered.is_empty() {
        return Ok(vec![]);
    }
    // GitHub's answer per followed stack, fetched once per number.
    let mut githubs: BTreeMap<u64, Option<GithubStack>> = BTreeMap::new();
    for (_, number) in &numbered {
        if githubs.contains_key(number) {
            continue;
        }
        match github.stack(*number).await {
            Ok(stack) => {
                githubs.insert(*number, stack);
            }
            Err(reason) => return Err(format!("stack #{number} could not be read: {reason}")),
        }
    }
    let mut applied = Vec::new();
    for (stack_index, number) in numbered {
        let AppliedStack {
            report,
            written,
            activity,
        } = match sync_stack(
            github,
            queue,
            group_id,
            stack_index,
            githubs[&number].as_ref(),
        )
        .await
        {
            Ok(Some(applied)) => applied,
            Ok(None) => continue,
            Err(reason) => {
                log::warn!(
                    "the stack follower of {} could not sync stack #{number} of '{group_id}': {reason}",
                    queue.queue_id
                );
                continue;
            }
        };
        publish(
            queue.bus.as_ref(),
            &MovedQueue {
                queue_session_id: &queue.queue_id,
                project_id: &queue.project_id,
                os_user: &queue.os_user,
            },
            group_id,
            &written,
            activity,
            queue.actor.clone(),
        )
        .await;
        applied.push(report);
    }
    Ok(applied)
}

/// One stack's applied change: its report, the queue as written (the activity's title is read from
/// it), and the change the activity carries.
struct AppliedStack {
    report: AppliedChange,
    written: WorkQueue,
    activity: WorkQueueChange,
}

/// Diff and apply one followed stack; `Ok(None)` when it is unchanged. The change is computed from
/// a fresh read, the added PRs' items are resolved (reused, else adopted), and both the application
/// and the badge are written on a candidate — a refusing apply leaves the queue unwritten.
async fn sync_stack(
    github: &dyn StackFollowGithub,
    queue: &FollowedQueue,
    group_id: &str,
    stack_index: usize,
    github_stack: Option<&GithubStack>,
) -> Result<Option<AppliedStack>, String> {
    let snapshot = read_queue(queue)
        .await
        .ok_or_else(|| "the queue could not be read".to_string())?;
    let change = stack_change(&snapshot, group_id, stack_index, github_stack)
        .map_err(|e| format!("stack #{stack_index} of '{group_id}': {e}"))?;
    if change.is_empty() {
        return Ok(None);
    }
    // The item each added PR joins as: reused, else adopted now.
    let mut item_for_pull: BTreeMap<u64, String> = BTreeMap::new();
    for (_, pull) in &change.added {
        if let Some(holder) = member_for_pull(&snapshot, pull.number, &pull.head_branch) {
            item_for_pull.insert(pull.number, holder);
            continue;
        }
        let pr = github.pull(pull.number).await.map_err(|e| {
            format!(
                "stack #{stack_index} of '{group_id}': reading PR #{}: {e}",
                pull.number
            )
        })?;
        let item_id = adopt(queue, &pr).await?;
        item_for_pull.insert(pull.number, item_id);
    }
    let report = AppliedChange::of(&change);
    let activity = WorkQueueChange::GroupStackChanged {
        stack_number: change.stack_number,
        added: report.added.clone(),
        removed: report.removed.clone(),
        reordered: change.reordered,
        gone: change.gone,
    };
    let written = write_applied_change(
        queue,
        group_id,
        stack_index,
        github_stack,
        &change,
        &item_for_pull,
    )
    .await?;
    Ok(Some(AppliedStack {
        report,
        written,
        activity,
    }))
}

/// The queue `queue` names, as a fresh read; `None` (logged) when it cannot be read.
async fn read_queue(queue: &FollowedQueue) -> Option<WorkQueue> {
    let store = queue.store.clone();
    let (project_id, queue_id) = (queue.project_id.clone(), queue.queue_id.clone());
    let read = tokio::task::spawn_blocking(move || {
        store
            .read(&project_id, &queue_id)
            .map(|record| record.stack)
    })
    .await
    .ok()?;
    match read {
        Ok(stack) => Some(stack),
        Err(error) => {
            log::warn!(
                "the stack follower of {} could not read its queue: {error}",
                queue.queue_id
            );
            None
        }
    }
}

/// Apply `change` and set the `stack-sync` badge, on a candidate written only when both are
/// accepted. Answers the queue as written.
async fn write_applied_change(
    queue: &FollowedQueue,
    group_id: &str,
    stack_index: usize,
    github_stack: Option<&GithubStack>,
    change: &StackChange,
    item_for_pull: &BTreeMap<u64, String>,
) -> Result<WorkQueue, String> {
    let store = queue.store.clone();
    let (project_id, queue_id) = (queue.project_id.clone(), queue.queue_id.clone());
    let group_id = group_id.to_string();
    let github_stack = github_stack.cloned();
    let change = change.clone();
    let item_for_pull = item_for_pull.clone();
    let badge = stack_sync_badge_text(&change);
    let write = tokio::task::spawn_blocking(move || {
        let mut failure: Option<String> = None;
        let written = store.update(&project_id, &queue_id, |stack| {
            let mut candidate = stack.clone();
            let outcome = apply_stack_change(
                &mut candidate,
                &group_id,
                stack_index,
                github_stack.as_ref(),
                &change,
                &item_for_pull,
            )
            .map_err(|e| e.to_string())
            .and_then(|()| {
                set_badge(
                    &mut candidate,
                    &group_id,
                    WorkItemBadge {
                        key: STACK_SYNC_BADGE_KEY.to_string(),
                        text: badge.clone(),
                        tone: BadgeTone::Info,
                    },
                )
                .map_err(|e| format!("{e:?}"))
            });
            match outcome {
                Ok(()) => *stack = candidate,
                Err(reason) => failure = Some(reason),
            }
        });
        written
            .map(|record| (record.stack, failure))
            .map_err(|error| format!("the queue could not be written: {error}"))
    })
    .await
    .map_err(|e| format!("the stack sync failed to finish: {e}"))?;
    match write {
        Ok((written, None)) => Ok(written),
        Ok((_, Some(reason))) => Err(reason),
        Err(reason) => Err(reason),
    }
}

/// The `(stack index, number)` pairs of `group_id`'s registered stacks. A `group_id` that names no
/// item, or an item that is no group, is refused.
async fn numbered_stacks_of(
    queue: &FollowedQueue,
    group_id: &str,
) -> Result<Vec<(usize, u64)>, String> {
    let stack = read_queue(queue)
        .await
        .ok_or_else(|| "the queue could not be read".to_string())?;
    let group = stack
        .node(group_id)
        .ok_or_else(|| format!("item '{group_id}' not found"))?;
    if !group.is_group() {
        return Err(format!("item '{group_id}' is not a group"));
    }
    let record = group
        .group
        .as_ref()
        .expect("a group item holds its group record");
    Ok(record
        .stacks
        .iter()
        .enumerate()
        .filter_map(|(index, stack)| stack.number.map(|number| (index, number)))
        .collect())
}

/// Adopt pull request `pr` as a new item of the queue, recording it as the item's assigned PR —
/// as the group tools adopt (`#pr-groups` 1/5).
async fn adopt(queue: &FollowedQueue, pr: &PrDetail) -> Result<String, String> {
    let pull_number = pr.number;
    let store = queue.store.clone();
    let (project_id, queue_id) = (queue.project_id.clone(), queue.queue_id.clone());
    let facts = AdoptedPrFacts {
        pull_number,
        title: pr.title.clone(),
        body: pr.body.clone(),
        head_branch: pr.head_branch.clone(),
        url: pr.url.clone(),
        phase: pr_phase(pr.state).to_string(),
    };
    let adopted = tokio::task::spawn_blocking(move || {
        let home = tddy_work_queue::item_ops::StoredWorkQueue {
            store: &store,
            project_id: &project_id,
            queue_id: &queue_id,
        };
        adopt_pr_as_stack_node(&home, facts, vec![])
    })
    .await
    .map_err(|e| format!("adopting PR #{pull_number} failed to finish: {e}"))?
    .map_err(|e| format!("adopting PR #{pull_number}: {e}"))?;
    let node_id = adopted.node_id.clone();
    let store = queue.store.clone();
    let (project_id, queue_id) = (queue.project_id.clone(), queue.queue_id.clone());
    let assigned = tddy_core::changeset::AssignedPr {
        number: pull_number,
        url: pr.url.clone(),
        head_branch: pr.head_branch.clone(),
    };
    tokio::task::spawn_blocking(move || {
        let mut failure: Option<String> = None;
        let written = store.update(&project_id, &queue_id, |stack| {
            if let Err(e) = item_links::assign_pr(stack, &node_id, assigned) {
                failure = Some(e.to_string());
            }
        });
        written
            .map(drop)
            .map_err(|e| format!("adopting PR #{pull_number}: {e}"))
            .and_then(|()| match failure {
                Some(reason) => Err(format!("adopting PR #{pull_number}: {reason}")),
                None => Ok(()),
            })
    })
    .await
    .map_err(|e| format!("adopting PR #{pull_number} failed to finish: {e}"))??;
    Ok(adopted.node_id)
}

/// `WorkItem.pr_status.phase`'s vocabulary for a PR's live state — a draft is still in play.
fn pr_phase(state: PrState) -> &'static str {
    match state {
        PrState::Open | PrState::Draft => "open",
        PrState::Merged => "merged",
        PrState::Closed => "closed",
    }
}

impl super::WorkQueueRpcHandler {
    /// At daemon startup: keep a follower on every queue that still has a group stack registered,
    /// so a registration survives a restart. Each reads as the GitHub user `users[]` maps the
    /// queue's owner to — a queue whose owner is no longer mapped, or whose repository this daemon
    /// cannot read, is left unfollowed and logged. A daemon that signs no tokens follows nothing.
    /// Answers how many queues are followed.
    pub async fn reattach_stack_followers(&self) -> usize {
        let Some(signer) = self.session_token_signer.clone() else {
            log::info!("stack followers are not re-attached: this daemon signs no session tokens");
            return 0;
        };
        let users = self.config.users.snapshot();
        let mut followed = 0;
        for (mapping, sessions_base) in self.sessions_bases_of(&users) {
            let store = self.stack_store(&sessions_base);
            for address in self.queues_with_registered_stacks(&store) {
                let armer =
                    super::schedule_watch::Armer::signed(signer.clone(), &mapping.github_user);
                let site = match self.pull_requests.site_for_session(
                    &mapping.os_user,
                    &address.queue_id,
                    &address.project_id,
                    &armer.token(),
                ) {
                    Ok(site) => site,
                    Err(status) => {
                        log::warn!(
                            "the stack follower of {} is not re-attached: {}",
                            address.queue_id,
                            status.message()
                        );
                        continue;
                    }
                };
                ensure_follower(StackFollowInputs {
                    queue: FollowedQueue {
                        store: store.clone(),
                        project_id: address.project_id.clone(),
                        queue_id: address.queue_id.clone(),
                        os_user: mapping.os_user.clone(),
                        bus: self.notification_bus.clone(),
                        actor: Actor::StackFollower,
                        now_ms: real_now_ms(),
                    },
                    site,
                });
                followed += 1;
            }
        }
        if followed > 0 {
            log::info!("re-attached the stack followers of {followed} work queue(s)");
        }
        followed
    }

    /// Every queue in `store` that has a group stack registered, across the registered projects.
    fn queues_with_registered_stacks(&self, store: &WorkQueueStore) -> Vec<WorkQueueAddress> {
        let projects = tddy_projects::project_storage::read_projects_on(
            self.fs.as_ref(),
            &store.projects_dir(),
        )
        .unwrap_or_default();
        projects
            .iter()
            .flat_map(|project| store.list(&project.project_id).unwrap_or_default())
            .filter(|record| !followed_stacks(&record.stack).is_empty())
            .map(|record| WorkQueueAddress {
                project_id: record.project_id,
                queue_id: record.queue_id,
                daemon_instance_id: self.local_instance_id(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, VecDeque};
    use std::time::Duration;

    use async_trait::async_trait;
    use pretty_assertions::assert_eq;
    use tddy_core::changeset::{AssignedPr, GroupStack, WorkItem, WorkItemGroup};
    use tddy_core::session_work_queue::SessionWorkQueues;
    use tddy_github::conditional::{ConditionalAnswer, ConditionalRead, GithubReadError};
    use tddy_github_inbox::{paths, GithubInbox};
    use tddy_session_activity::session_notifications::{
        RecordingSessionNotificationSubscriber, SessionNotificationBus,
    };

    use super::*;

    const PROJECT: &str = "proj-stack-follow";
    const OWNER: &str = "queue-owner-stack-follow";
    /// 2026-07-19, as the inbox tests' injected time.
    const T0: u64 = 1_795_000_000_000;
    /// The stack every scripted answer in this module's world describes.
    const STACK: u64 = 1100;

    fn repo() -> RepoSlug {
        RepoSlug {
            owner: "acme".to_string(),
            name: "app".to_string(),
        }
    }

    /// GitHub answering each path from a queue (the last answer repeats), recording each request's
    /// ETag — as the inbox's own tests script it.
    #[derive(Default)]
    struct AScriptedGithub {
        answers: Mutex<HashMap<String, VecDeque<ConditionalAnswer>>>,
        requests: Mutex<Vec<(String, Option<String>)>>,
    }

    impl AScriptedGithub {
        fn answering(self, path: String, answer: ConditionalAnswer) -> Self {
            self.answers
                .lock()
                .unwrap()
                .entry(path)
                .or_default()
                .push_back(answer);
            self
        }

        fn reads_of(&self, path: &str) -> usize {
            self.requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(requested, _)| requested == path)
                .count()
        }
    }

    #[async_trait]
    impl ConditionalRead for AScriptedGithub {
        async fn get(
            &self,
            path: &str,
            if_none_match: Option<&str>,
        ) -> Result<ConditionalAnswer, GithubReadError> {
            self.requests
                .lock()
                .unwrap()
                .push((path.to_string(), if_none_match.map(str::to_string)));
            let mut answers = self.answers.lock().unwrap();
            let queue = answers
                .get_mut(path)
                .unwrap_or_else(|| panic!("unscripted request to {path}"));
            Ok(if queue.len() > 1 {
                queue.pop_front().unwrap()
            } else {
                queue.front().cloned().expect("an answer")
            })
        }
    }

    struct ReadsThrough(Arc<AScriptedGithub>);

    impl tddy_github_inbox::RepoReaders for ReadsThrough {
        fn reader_for(&self, _repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError> {
            Ok(self.0.clone())
        }
    }

    fn modified(body: impl Into<String>, etag: &str) -> ConditionalAnswer {
        ConditionalAnswer::Modified {
            body: body.into(),
            etag: Some(etag.to_string()),
            poll_interval_ms: Some(60_000),
            rate_limit: None,
        }
    }

    /// Stack #1100 holding `pulls`, bottom first — the shape the inbox's own tests script.
    fn a_stack_of(pulls: &[u64]) -> String {
        let pulls: Vec<String> = pulls
            .iter()
            .map(|n| {
                format!(
                    r#"{{"number":{n},"state":"open","draft":true,"merged_at":null,"html_url":"https://github.com/acme/app/pull/{n}","head":{{"ref":"feat/{n}","sha":"sha-{n}"}},"base":{{"ref":"master"}}}}"#
                )
            })
            .collect();
        format!(
            r#"{{"number":1100,"url":"https://api.github.com/repos/acme/app/stacks/1100","base":{{"ref":"master"}},"open":true,"pull_requests":[{}]}}"#,
            pulls.join(",")
        )
    }

    /// Pull request `number`, open, on the branch the stack's pulls name it on.
    fn a_pr_of(number: u64) -> String {
        format!(
            r#"{{"number":{number},"state":"open","title":"automation tools","body":"","html_url":"https://github.com/acme/app/pull/{number}","head":{{"ref":"feat/{number}","sha":"sha-{number}"}},"base":{{"ref":"master"}}}}"#
        )
    }

    fn an_item_on_pr(id: &str, number: u64, member_of: Option<&str>) -> WorkItem {
        WorkItem {
            node_id: id.to_string(),
            title: format!("PR #{number}"),
            branch: Some(format!("feat/{number}")),
            member_of: member_of.map(str::to_string),
            pr: Some(AssignedPr {
                number,
                url: format!("https://github.com/acme/app/pull/{number}"),
                head_branch: format!("feat/{number}"),
            }),
            ..WorkItem::default()
        }
    }

    /// `g1` groups stack #1100 as n1 (#1096) under n2 (#1097).
    fn the_grouped_stack() -> WorkQueue {
        WorkQueue {
            version: 1,
            nodes: vec![
                an_item_on_pr("n1", 1096, Some("g1")),
                an_item_on_pr("n2", 1097, Some("g1")),
                WorkItem {
                    group: Some(WorkItemGroup {
                        stacks: vec![GroupStack {
                            number: Some(STACK),
                            members: vec!["n1".to_string(), "n2".to_string()],
                        }],
                        free: vec![],
                    }),
                    ..WorkItem {
                        node_id: "g1".to_string(),
                        title: "#automations".to_string(),
                        ..WorkItem::default()
                    }
                },
            ],
            ..Default::default()
        }
    }

    /// A temp store whose queue holds [`the_grouped_stack`], its inbox scripted by `github`, and a
    /// follower started on it — as a restarted daemon's re-attachment leaves a queue.
    struct AFollowedStack {
        _data: tempfile::TempDir,
        store: WorkQueueStore,
        inbox: Arc<GithubInbox>,
        github: Arc<AScriptedGithub>,
    }

    impl AFollowedStack {
        /// A GitHub whose events feed is quiet and whose stack #1100 answers `stack` in turn, then
        /// answers the adopted PR's row once read.
        fn a_github_answering(stack: Vec<ConditionalAnswer>) -> Arc<AScriptedGithub> {
            let mut github = AScriptedGithub::default()
                .answering(paths::events(&repo()), modified("[]", "e1"))
                .answering(paths::events(&repo()), Self::not_modified());
            for answer in stack {
                github = github.answering(paths::stack(&repo(), STACK), answer);
            }
            Arc::new(github.answering(paths::pull(&repo(), 1110), modified(a_pr_of(1110), "p1")))
        }

        fn not_modified() -> ConditionalAnswer {
            ConditionalAnswer::NotModified {
                poll_interval_ms: Some(60_000),
                rate_limit: None,
            }
        }

        fn started(github: Arc<AScriptedGithub>) -> Self {
            let data = tempfile::tempdir().expect("temp data dir");
            SessionWorkQueues::with_fs(data.path().join("sessions"), tddy_fs_testing::disk_fs())
                .create_for_session(OWNER, PROJECT, 0)
                .expect("the owner gets its queue");
            let store = WorkQueueStore::with_fs(data.path(), tddy_fs_testing::disk_fs());
            store
                .update(PROJECT, OWNER, |queue| *queue = the_grouped_stack())
                .expect("the queue is filled");
            let inbox = Arc::new(GithubInbox::new(Arc::new(ReadsThrough(Arc::clone(
                &github,
            )))));
            Self {
                _data: data,
                store,
                inbox,
                github,
            }
        }

        /// Start a follower on the queue — as the daemon's re-attachment does. `Some` of the new
        /// follower's handle when one started; `None` when one is already following (it is nudged).
        fn ensure(
            &self,
            bus: Option<Arc<SessionNotificationBus>>,
        ) -> Option<tokio::task::JoinHandle<()>> {
            ensure_follower(StackFollowInputs {
                queue: FollowedQueue {
                    store: self.store.clone(),
                    project_id: PROJECT.to_string(),
                    queue_id: OWNER.to_string(),
                    os_user: "dev".to_string(),
                    bus,
                    actor: Actor::StackFollower,
                    // The test frame's clock: its steps run from `T0`.
                    now_ms: Arc::new(|| T0),
                },
                site: PullRequestSite {
                    inbox: self.inbox.clone(),
                    repo: repo(),
                },
            })
        }

        async fn step(&self, now: u64) {
            self.inbox.step(now).await;
        }

        /// Wait until stack #1100 has been read `reads` times.
        async fn wait_for_stack_reads(&self, reads: usize) {
            let github = Arc::clone(&self.github);
            let path = paths::stack(&repo(), STACK);
            until(
                async move || github.reads_of(&path) >= reads,
                "the follower's first stack read",
            )
            .await;
        }

        fn queue(&self) -> WorkQueue {
            self.store
                .read(PROJECT, OWNER)
                .expect("the queue reads")
                .stack
        }

        /// The group's stack members, as the store holds them right now.
        fn stack_members(&self) -> Vec<String> {
            self.queue()
                .node("g1")
                .and_then(|group| group.group.clone())
                .expect("the group")
                .stacks[0]
                .members
                .clone()
        }

        fn set_stack_number(&self, number: Option<u64>) {
            self.store
                .update(PROJECT, OWNER, |queue| {
                    let group = queue
                        .nodes
                        .iter_mut()
                        .find(|node| node.node_id == "g1")
                        .expect("the group");
                    group.group.as_mut().expect("a group").stacks[0].number = number;
                })
                .expect("written");
        }
    }

    /// Wait until `condition` holds, polling; refuses to wait forever.
    async fn until<F>(mut condition: F, what: &str)
    where
        F: AsyncFnMut() -> bool,
    {
        for _ in 0..250 {
            if condition().await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{what} never came to pass");
    }

    #[tokio::test]
    async fn an_upstream_stack_change_is_applied_to_the_group_without_a_tool_call() {
        // Given — a followed stack #1100 the inbox answers first as the queue holds it, then with
        // #1110 joined between #1096 and #1097
        let github = AFollowedStack::a_github_answering(vec![
            modified(a_stack_of(&[1096, 1097]), "s1"),
            modified(a_stack_of(&[1096, 1110, 1097]), "s2"),
        ]);
        let world = AFollowedStack::started(github);
        world.ensure(None);
        world.wait_for_stack_reads(1).await;

        // When — the cadence runs after #1110 joined upstream
        world.step(T0).await;
        world
            .step(T0 + tddy_github_inbox::STACK_POLL_INTERVAL_MS)
            .await;
        until(
            async || world.stack_members().len() == 3,
            "#1110's adoption into the group",
        )
        .await;

        // Then — #1110 sits between #1096 and #1097 as a member holding it, adopted as a new item
        let adopted = world
            .queue()
            .nodes
            .iter()
            .find(|item| item.pr.as_ref().is_some_and(|pr| pr.number == 1110))
            .expect("#1110 was adopted")
            .node_id
            .clone();
        assert_eq!(
            world.stack_members(),
            vec!["n1".to_string(), adopted, "n2".to_string()]
        );
    }

    #[tokio::test]
    async fn each_applied_change_publishes_one_group_stack_changed_activity_and_sets_the_badge() {
        // Given — the same followed stack, with the queue owner's notifications recorded
        let recorded = Arc::new(RecordingSessionNotificationSubscriber::new());
        let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&recorded)));
        let github = AFollowedStack::a_github_answering(vec![
            modified(a_stack_of(&[1096, 1097]), "s1"),
            modified(a_stack_of(&[1096, 1110, 1097]), "s2"),
        ]);
        let world = AFollowedStack::started(github);
        world.ensure(Some(bus));
        world.wait_for_stack_reads(1).await;

        // When — the cadence runs after #1110 joined upstream; the change is applied and then
        // announced, so the wait is on the announcement — the last thing to happen, and proof
        // the applied change it reports is already written
        world.step(T0).await;
        world
            .step(T0 + tddy_github_inbox::STACK_POLL_INTERVAL_MS)
            .await;
        until(
            async || !recorded.received().is_empty(),
            "the GroupStackChanged activity",
        )
        .await;

        // Then — one activity, and the badge naming the change
        let texts: Vec<String> = recorded
            .received()
            .into_iter()
            .map(|notification| notification.text)
            .collect();
        let badge = world
            .queue()
            .node("g1")
            .expect("the group")
            .badges
            .iter()
            .find(|badge| badge.key == "stack-sync")
            .map(|badge| badge.text.clone());
        assert_eq!(
            (
                texts,
                badge,
                world
                    .queue()
                    .node("g1")
                    .and_then(|group| group.group.clone())
                    .map(|group| group.stacks.len())
            ),
            (
                vec!["Work item #automations (g1) followed stack #1100: +#1110, by the stack follower".to_string()],
                Some("stack #1100: +#1110".to_string()),
                Some(1)
            )
        );
    }

    #[tokio::test]
    async fn the_follower_is_reattached_at_daemon_start_and_stops_when_no_group_stack_is_registered(
    ) {
        // Given — a queue whose group holds stack #1100, as a restarted daemon's store does
        let github =
            AFollowedStack::a_github_answering(vec![modified(a_stack_of(&[1096, 1097]), "s1")]);
        let world = AFollowedStack::started(github);

        // When — the daemon re-attaches its followers
        let first = world.ensure(None).expect("the re-attached follower starts");
        world.wait_for_stack_reads(1).await;

        // Then — one follower per queue: a second start is no second follower
        assert!(
            world.ensure(None).is_none(),
            "a queue is followed by one follower"
        );

        // When — the group's stack is no longer registered (its number forgotten, as a gone
        // stack's is) and the follower is nudged
        world.set_stack_number(None);
        assert!(
            world.ensure(None).is_none(),
            "the running follower is nudged, not replaced"
        );

        // Then — the follower stops …
        let stopped = tokio::time::timeout(Duration::from_secs(10), first).await;
        assert!(stopped.is_ok(), "the follower stopped");

        // … and a later start attaches a new follower — the re-attachment a restart does
        world.set_stack_number(Some(STACK));
        assert!(
            world.ensure(None).is_some(),
            "a follower is kept again once a stack is registered"
        );
    }
}
