# Initial discovery — `#pr-groups` n2 group-rows (`2026-12-03-work-item-group-rows`)

Companion of [`2026-12-03-work-item-group-rows.md`](./2026-12-03-work-item-group-rows.md). Exploration 1 below is the whole streak's
discovery dump, copied in full; this node's own focus is its Exploration 1 (web files) and the interview decisions.

## Exploration 1 — whole-streak discovery (copied 2026-12-03)

**Temporary whole-work dump.** Never committed on a streak branch; each node copies it as
Exploration 1 of its own `{slug}-initial-discovery.md`.

### Conclusions

_(filled as explorations land)_

### Exploration 1 — work-queue data model, wire shape, tools, web (2026-12-03)

- `WorkItem` (`packages/tddy-changeset/src/changeset/work_queue.rs:62`) holds at most one PR:
  `pr: Option<AssignedPr { number, url, head_branch }>`, plus `branch`, `session_id`,
  `linked_sessions`, `parents` (git base), `needs` (behaviour deps), `labels`, `badges`, `files`,
  `pr_status`, `internal_status`, `display_order`. `WorkQueue { version, nodes, schedules, revision }`.
- Wire shape: the queue travels as JSON (`work_queue_json`) in `GetWorkQueueResponse`,
  `WorkQueueSnapshot` and `WorkItemLinksResponse`; the web parses it with `parseWorkQueue`
  (`packages/tddy-workqueue-web/src/workQueue.ts`). Live status is a separate stream:
  `StreamWorkQueueStatus → WorkQueueStatusView { items: [WorkItemStatus], unavailable_reason, schedules }`;
  `WorkItemStatus` is one PR per item (`pr`, checks counts, `checks`, `wave`, `binding_needs`,
  `leaks`, `line`) — `packages/tddy-service/proto/work_queue.proto:557-611`.
- `gh stack` is read only as optional lineage annotation: `tddy_github::gh_stack::gh_stack_membership`
  runs `gh stack view --json` in a repo dir and returns the branch names of the stack a branch is in
  (`packages/tddy-github/src/gh_stack.rs`); used by `tddy-daemon-rpc/src/work_queue/lineage.rs:151`.
- Tools: catalogue in `packages/tddy-tool-engine/src/work_queue_tools.rs` (+ `work_item_link_tools.rs`,
  annotation/file/lineage/waves/commit-flow/schedule tool modules); the daemon serves them in
  `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools*`. Access is per queue: owner gets all,
  an addressed (linked) session gets only `work_queue_status`, `work_pr_read`, `work_item_list_files`.
- Web: `packages/tddy-workqueue-web/src/{WorkQueueView,WorkItemList,WorkItemRow,WorkItemRowDetails,
  WorkItemPrBadge,WorkItemChecksSummary,WorkQueueLiveStatus}.tsx`; one story file
  `packages/tddy-storybook/src/tddy-workqueue-web/WorkItemList.stories.tsx`.
- AGENTS.md "Agents and models": a spawned session pairs harness↔model family; when unspecified and
  guidance does not settle it, ask the operator — never fall back.

### Exploration 2 — the two folded-in gaps (2026-12-03, Explore subagent; code-read, not run)

**A. CI only for an item's single PR.** `packages/tddy-work-queue/src/inbox_reads.rs`:
`item_check_summaries` (~L91-130) picks one head per item — `item.pr` → `inbox.pr(repo, n)`, else
`item.branch` → `inbox.pr_for_head`, else `continue`; checks via `inbox.checks_at(repo, head_sha)`.
`work_queue_status_view` (~L134) builds `WorkItemStatus` from `item.pr.head_branch.or(item.branch)`.
`assemble_views_through_inbox` (~L47) reads one branch per item (`resolve_stack_node_branch`,
work_queue.rs:427). Callers: status stream `tddy-daemon-rpc/src/work_queue/status_stream.rs:102`;
tool `exec_tool/work_queue_tools/queue_legs.rs:17-79, 344-378` (`status_through_inbox` →
`refresh_through_inbox`). A group whose members are items gets per-member checks for free; the
roll-up is new.

**B. "no credential vault is available to this session start".** Display of
`SessionIdentityRefusal::NoVaultsConfigured` (`tddy-agent-launch/src/session_acting_identity.rs:62`),
raised in `vault_store()` (~L386) when `vaults` is `None`. Path: status refresh and stream →
`pull_requests.site_for_session` (`tddy-session-lifecycle/src/connection_service/svc_trunk_watch_wiring.rs:392`)
→ `HostTrunkSource::feed_for` (~L225) → `project_account_token(&self.host, …)` (~L191) →
`SessionAccountAccess::for_subject(host.credential_vaults(), …)`. **Inferred root cause (builder
order):** `with_trunk_watch` (~L298) stores `HostTrunkSource { host: self.clone() }` at
`tddy-daemon/src/runtime/mount.rs:107`, but vaults are attached later at
`tddy-daemon/src/runtime/mount_host.rs:379` (`with_credential_vaults`); `credential_vaults` is a plain
`Option<Arc<_>>` (connection_service.rs:175), so the clone keeps `None` forever. Every vault-backed
inbox read through that host fails (trunk subscription, PR tab); local-gh projects unaffected.
`work_pr_read` works because `work_queue_tool_port` (`exec_tool/work_queue_tools.rs:310`) builds
`SessionAccountAccess::new(self.project_home_host.credential_vaults.clone(), …)` per call.
Fix: attach vaults before `with_trunk_watch`, or make `HostTrunkSource` read vaults through a shared
handle. Regression test: build the host in production order, assert `site_for_session` resolves a
vault token. Independent of groups.

### Exploration 3 — GitHub stack API (2026-12-03)

`gh-stack` v0.3.0 (installed) calls REST endpoints `repos/{o}/{r}/stacks?per_page&page`,
`repos/{o}/{r}/stacks?pull_request=N`, `repos/{o}/{r}/stacks/{n}`, `…/stacks/{n}/add`,
`…/stacks/{n}/unstack` (strings of the binary). `gh stack view --json` reads only local tracking.
So membership of a registered stack is readable from GitHub by number or by member PR — the inbox
can poll `stacks/{n}` with an ETag like its other rows. The response shape is not documented here;
pass 2 must capture one real response (`gh api repos/uppin/tddy-coder/stacks/1105`) as the fixture.

### Interview decisions (2026-12-03, operator)

1. Members are **nested work items** (each member PR is a normal item pointing at its group).
2. **Members are the units** for needs, waves, schedules and land; the group has no needs; its wave
   is the max of its members'; scheduling a merge on a group arms each member in stack order.
3. Stack changes upstream are **detected by the GitHub inbox, produce an event, and are applied
   automatically** (new PRs adopted as members, removed ones detached, order updated).
4. The group session gets a **worktree per member, created on demand** (a tool call per member).
5. Fold-in A (multi-PR CI) is solved by groups inside the core node; fold-in B (vault) is a
   **standalone** PR in this streak.
6. Split approved: stack `group-model` = n1 core → n3 web → n4 group session → n5 stack drift;
   standalone n2 vault fix. Waves 1: n1, n2 · 2: n3 · 3: n4, n5.

### Exploration 4 — vault root cause verified by reading (2026-12-03)

Confirmed in code: `tddy-daemon/src/runtime/mount.rs:104-110` builds the host then calls
`.with_trunk_watch(..)`, whose body (`svc_trunk_watch_wiring.rs:298-310`) stores
`HostTrunkSource { host: self.clone(), .. }`; the vaults are attached only afterwards, in
`install_session_host` (`mount.rs:125` → `mount_host.rs:377-380`, `with_credential_vaults`). The clone
keeps `credential_vaults: None` (`connection_service.rs:175`, initialised `None` at
`svc_host_builders.rs:105`). `project_account_token` (`svc_trunk_watch_wiring.rs:191-207`) then
fails with `NoVaultsConfigured`'s Display for every non-local-gh project: the status stream's and
`work_queue_status`'s `site_for_session`, the orchestrator trunk subscription and the PR tab.
`mount_host.rs:381-383` already warns about the same hazard for the RPC families.

### Exploration 5 — inbox rows, queue writers, activity events (2026-12-03, Explore subagent; code-read)

**Inbox (`packages/tddy-github-inbox/src`).** `EventKind { Pr, Checks, Comments, Push }` (lib.rs:46);
`RowKey { Pr, PrForHead, ChecksAt, Conversation, PrCommits, BranchCommits }` (lib.rs:59); typed public
readers per row (`pr()` :228, `branch_commits()` :315). `rows.rs`: `RowValue` (:21), `paths_of` (:113),
`fetch` (:129, ETag; `changed` computed at :171), `parse` (:180). `paths.rs` holds one fn per endpoint.
`repo.rs`: freshness (:27, `FEEDLESS_ROW_TTL_MS` 30 s), single-flight `read` (:131), `invalidate` (:67),
`announce_changed` (:84), `pending_check_rows` (:48). `feed.rs::step_repo` (:133) runs three cadences:
events feed (`X-Poll-Interval`, default 60 s), pending checks every 30 s, updated-pulls sweep every
15 min. `subscriptions.rs`: `RowKey::event_kind` (:9, exhaustive), `Subscribers::publish` (:54).
**A `RowKey::Stack { number }`** touches `paths_of`, `parse`, `event_kind`, a `RowValue::Stack`, a
`paths::stack`, a `GithubInbox::stack()` reader, probably a new `EventKind::Stack`, and the external
exhaustive match `svc_pr_watch_wiring.rs::announced_pr` (:216-234). **GitHub's events feed carries no
stack event**, so a stack row needs its own poll list (like `pending_check_rows` + `poll_pending_checks`
→ `announce_changed`) and a `Pacing` due time. No `stacks/{n}` call exists anywhere yet.

**Conditional reads.** `tddy_github::conditional::ConditionalRead::get(path, if_none_match)` (:76),
`ConditionalAnswer::{NotModified, Modified{body, etag,..}}` (:27); REST (:151) and `gh api -i` (:214)
transports both take any path — a stack read needs only a path fn and a parser.

**Queue writers on inbox events.** `status_stream.rs::stream_work_queue_status_rpc` (:19, subscribes at
:83 to all four kinds) is read-only and lives only while a viewer watches. The background writer is
`schedule_watch.rs`: `watch()` (:193, subscribes :211, loops `evaluate_and_fire` / `events.next()`),
`WatchInputs` (:82), `ensure_watcher` (:175, one per queue), `reattach_armed_schedules` (:247, startup);
it ignores which event arrived and stops when nothing is armed. Queue writes go through
`WorkQueueStore::update(project_id, queue_id, f)` (`tddy-changeset/src/work_queue_store.rs:121`). A
stack-follow watcher is a sibling of it with its own keep-alive (the queue has a group with a
registered stack).

**Activity events.** `tddy-session-activity/src/work_queue_activity.rs`: `enum WorkQueueChange`
(:19 — Reordered, ParentsChanged, Landed, Propagated, Refused, ScheduleFired), published with
`source: WorkQueue` (:86); module doc: "every queue event is a `WorkQueueChange` variant, not a watch
kind". Cheapest route: `WorkQueueChange::GroupStackChanged { .. }` + its `describe` arm (:105), published
through `tddy-daemon-rpc/src/work_queue/move_activity.rs::publish` (:114) with a daemon `Actor` (:40).
A brand-new watch kind would touch ~10 places (kernel `SessionNotificationSource`, `WatchKind` +
`ALL` [14], matcher, log retention, DTO, streams, telegram, tool kinds, self-watch gate, wake guard).
PR activity: `pr_activity.rs` (`PrWatcher` :73, `on_pr_changed` :185); wiring
`svc_pr_watch_wiring.rs:170` driven from `svc_trunk_watch_wiring.rs:375-376`. Operator decisions in
`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`: PR events never wake anyone; no
baselines persisted.

### Exploration 6 — spawn, worktrees, access (2026-12-03, Explore subagent; code-read)

**`work_item_spawn_session`.** Parsed at `tddy-tool-engine/src/work_item_git_tools.rs:286` into
`WorkItemGitOp::SpawnChild`; owner-only (`is_stack_git_tool_offered_to`, :63-65). Daemon:
`DaemonStackGitTools::run_stack_git_op` (`tddy-daemon-rpc/src/exec_tool/work_item_git_tools.rs:190-203`)
→ `spawn_child` (`…/work_item_git_tools/item_git_legs.rs:151-300`): refuses a node that owns a branch,
needs `branch_suggestion`; `session_type`/`model` from the caller's `.session.yaml` when not given (no
session_type anywhere → error; model defaults to ""); brief = title + description; builds
`StartSessionArgs { session_type, model, work_queue_parent, work_queue_parent_daemon_instance_id,
work_item_id, new_branch_name, branch_worktree_intent: "new_branch_from_base", initial_prompt, .. }`;
`self.home.start_session(project_id, caller.session_id, args)` (`exec_tool/project_home/port.rs:124`);
polls `get_session_start` ≤ 120 s; records `node.session_id` + `node.branch` (not `linked_sessions`).
Start files: `start_request_with_work_item_files` (`tddy-agent-launch/src/work_item_start_files.rs:98`).

**Worktrees.** Start path `provision_cli_worktree` → `cut_worktree` (`tddy-agent-launch/src/cli_session_worktree.rs:59,:228`)
→ `tddy_session_split::service_util::create_session_worktree` (:199) →
`setup_worktree_for_session_with_optional_chain_base` (`tddy-session-worktree/src/worktree.rs:205`);
intents at :16 (`NewBranchFromBase`, `WorkOnSelectedBranch` :67 reuses an existing worktree). **A
session has exactly one worktree** (`cs.worktree`). Layout `<main_repo_path>/.worktrees/<name>`
(`tddy_git::worktree_dir`, `tddy-git/src/worktree.rs:9`). **No API creates an additional worktree for a
running session** (`spawn_chain_child_worktree` is `unimplemented!`, `session_chain.rs:337`; subagent
worktrees fork the caller's HEAD on `tddy/subagent/...`). Building blocks:
`tddy_git::add_worktree_for_existing_branch(repo_root, name, branch)` (`tddy-git/src/worktree.rs:263`),
`worktree_path_for_branch` (:230), `GitEnv::worktree_for(node, repo_root)`
(`exec_tool/work_item_git_tools/git_work.rs:248`).

**Access.** `work_queue_access_of(caller, owner, queue)` (`tddy-tool-engine/src/work_queue_access.rs:24-43`):
`Owner` for the owner; `Addressed` when any item's `session_id` is the caller or lists it in
`linked_sessions` — queue-wide, not per item. Daemon `access_to` (`exec_tool/work_queue_tools.rs:413`) →
`caller_records::access_to_queue_here` (:80); offered list via `work_queue_caller_from_records` (:48) and
`with_work_tools_offered_to` (:122). A group-session-only tool needs a new rule there and a serve-time
check against the group item.

**Disk.** No free-space check before creating a worktree.
`tddy-worktree-service/src/filesystem_space.rs`: `local_filesystem_space` (`df -Pk`, :17),
`LOW_FREE_SPACE_BYTES` = 25 GiB (:34), used only for report flags.
