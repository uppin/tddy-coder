# Project concept

**Status:** Current  
**Supersedes (connection UX):** Session selection by raw repo path alone — users now work through **Projects**.

## Summary

A **Project** is a named configuration linking a **git URL** to a **main repository path** on disk (the clone root, not a git worktree). Projects are **per OS user**, stored in `~/.tddy/projects/projects.yaml`. **Sessions** reference a **project id** in `.session.yaml` and in the `ConnectionService` API.

## Data model

| Field | Description |
|--------|----------------|
| `project_id` | UUID, assigned at creation |
| `name` | User-chosen name; also used as the directory name under the repos base |
| `git_url` | Remote URL (e.g. `https://github.com/org/repo.git`) |
| `main_repo_path` | Absolute path to the cloned repository |
| `main_branch_ref` | Optional. Remote-tracking ref (`origin/<path>`) used as the integration base for worktree fetch and checkout (e.g. `origin/main`, `origin/release/2025`). Set/updated from the Projects UI. Omitted (legacy) rows resolve live at resolution time (`origin/master` → `origin/main` → `origin/HEAD`); see [Git integration base ref](../coder/git-integration-base-ref.md). |
| `accounts` | Optional. The accounts the project uses, as provider and account id pairs, at most one per provider. Ids are minted by the credential vault of the host that stored them. Empty means no account is assigned. Set from the Projects UI; see [Account assignment](#account-assignment). |
| `local_gh` | Optional, off by default. The project's sessions take their GitHub identity from the host's own `gh` login instead of an account; see [Local gh](#local-gh). |
| `home_session_id` | Optional, per host. The session the project runs as its **main** ([project-home session](#project-home-session)) on this host, recorded by `EnsureProjectHomeSession`. Absent means main is not set up. A `home_agent` key in an older row is ignored on read and not written back. |
| `orchestrator_defaults` | Optional, per host. The defaults the New-session modal's Orchestrator kind starts with: `session_type`, `model`, `effort` and `provider_account_id`, each optional (absent means the host's or agent's default). Set by `SetProjectOrchestratorDefaults` to the one host the request names and listed on `ProjectEntry.orchestrator_defaults`; an all-default save clears the field. See [Session drawer § Project settings pane](../web/session-drawer.md#project-settings-pane). |
| `host_repo_paths` | Per-host (or per-daemon-instance) checkout paths keyed by host key; see multi-host daemon docs. |
| `deleted_at` | Optional. RFC 3339 time the project was soft-deleted; present means deleted. See [Renaming, deleting and restoring a project](#renaming-deleting-and-restoring-a-project). |
| `deleted_by` | Optional. The GitHub user who deleted the project. |
| `restored_at` | Optional. RFC 3339 time the project was last restored. |

`deleted_at`, `deleted_by` and `restored_at` sit on the row itself and are written only when set, so a
live row carries none of them and a row written before they existed reads as live.

## Account assignment

A project names the credential-vault account it uses for each provider. Different projects may use
different accounts, and several projects may share one. A project uses **one
account per provider**; assigning two for the same provider is refused, naming the provider.
Setting accounts replaces the whole list. It is written to the one host the request names; other hosts owning the same `project_id` keep their own rows (see [the open TODO](../../dev/todo/2026-10-14-project-account-assignment-reaches-one-host.md)).

A project with no account assigned for a provider resolves to **no account**. Operations that need
one fail saying so; they never fall back to the caller's own login, to the only account in the vault,
or to an unauthenticated request. An assignment can name an account that a given host's vault does
not hold; that host reports the assignment as present but unavailable on this host, which is
distinct from not assigned. The assignment is stored by the project registry and interpreted by the
accounts service against the host's vault.

## Local gh

A project can be switched to **Local gh** from its card. Its sessions then act as the host's GitHub CLI
login rather than a vault account ([per-project GitHub identity](github-identity.md#local-gh)).

- **Setting it replaces the GitHub assignment.** Turning it on removes the project's GitHub account
  assignment in the same write; other providers' assignments stay. Turning it off leaves the project
  with no GitHub account assigned.
- **The two sources never coexist.** A project with a GitHub account assigned together with Local gh
  is refused (`InvalidArgument`), naming both and saying to turn Local gh off first.
- **The setting travels with the account list** in `SetProjectAccounts`; there is no separate request.
  Like the assignment it is written to the one host the request names, so another host owning the same
  `project_id` keeps its own row (see [the open TODO](../../dev/todo/2026-10-14-project-account-assignment-reaches-one-host.md)).
- **Which source a session uses.** A session started with an explicit source (a start forwarded from
  another host carries the forwarding host's) uses it, and remembers it for its resumes. Otherwise it
  uses this host's row: Local gh when set, the vault assignment as before.
- **Local gh needs a readable git URL**: its host decides which `gh` login is asked, and one that
  cannot be read is refused rather than assumed to be `github.com`.

## Storage

- **Projects registry:** `~/.tddy/projects/projects.yaml` (list of projects).
- **Work queues:** not project records. A work queue belongs to the session that owns it and lives in that session's directory (`<sessions>/<session_id>/work-queue.yaml`); a project's queues are its sessions' queues. See [PR stacking § Where a stack lives](../coder/pr-stacking.md#where-a-stack-lives).
- **Clone location (default):** `{home}/{repos_base_path}/{name}/` where `repos_base_path` comes from daemon config (default: `repos`).
- **Optional override:** `CreateProject` may set **`user_relative_path`** (POSIX path relative to the user’s home, e.g. `Code/my-app` or `~/Code/my-app`). When set, the clone destination is that path instead of `{repos_base}/{name}/`.

## Daemon configuration

```yaml
# Optional; default is "repos" under each user's home directory
repos_base_path: "repos"
```

## Create project behavior

0. **A deleted project of the same repository is restored instead.** A soft-deleted project on this
   host with the same `git_url` (compared trimmed), or whose checkout is the destination resolved in
   step 1, is [restored](#restoring) on every host owning it and returned. Nothing is cloned and no
   second row is added; the project keeps its own name.
1. Resolve destination: `{repos_base}/{name}/`, **unless** `user_relative_path` is non-empty — then `{home}/{user_relative_path}` (normalized; `..` and absolute paths are rejected).
2. **If that path already exists** (checked as the target OS user): **no clone** — the existing directory is registered as `main_repo_path`.
3. Otherwise: run `git clone` as the target OS user, then register the project. The clone has no deadline,
   and it lands the way a session-start clone does (below): complete at the destination, or not at all.
   `CreateProject` and `AddProjectToHost` are unary, so they report no clone progress.

## Renaming, deleting and restoring a project

`UpdateProject`, `DeleteProject` and `RestoreProject` act on the **logical project**: every host
holding a row for its `project_id`. The daemon that receives the request applies it to its own row,
then forwards the same request, marked `local_only`, to every eligible peer at once. A peer without
the row answers `not_found` and is skipped. A peer that does not answer, or answers with another
error, is listed in the response's `unconfirmed_hosts` with the reason; whether it holds the project
is unknown. The response also lists `applied_hosts` and carries the row of the first host that applied
the change (the receiving host's, when it owns one). A project no reachable host owns is `not_found`.

### Renaming

`UpdateProject` sets the project's display `name`, validated as `CreateProject` validates it (not
empty, no `/`, no `..`), and refused before any host changes. Only the name is editable here:
`git_url`, `main_repo_path` and `project_id` are the project's identity, and the default branch and
accounts have their own requests. Renaming does not move the checkout. A host that missed a rename
keeps the old name until the rename is repeated
([TODO](../../dev/todo/2026-11-15-project-rename-reaches-offline-hosts-only-on-retry.md)).

### Deleting

Deleting is **soft**. Each host's row is tombstoned with `deleted_at` and `deleted_by`, and nothing
else changes: the main checkout, worktrees, session directories, PR stacks and settings all stay on
disk. Deleting a deleted project keeps its first tombstone.

- **Running sessions refuse it.** The delete first asks every reachable host for the project's
  running sessions (a recorded process that is alive), its project-home sessions excepted;
  orchestrator sessions count. Any answer refuses the whole delete (`failed_precondition`), naming each
  session and its host, and no host is tombstoned. A host that cannot be reached is not checked.
- **One tombstone everywhere.** The receiving host stamps the time and author once; every host
  stores the same tombstone.
- **Main is stopped, not removed.** Each host that applies the delete sends SIGTERM to the project's
  running project-home sessions, as [Terminating a session](#terminating-a-session) does. Their
  records and the row's `home_session_id` are kept, so main comes back with
  `EnsureProjectHomeSession` after a restore. The stopped ids are returned in `stopped_session_ids`.
- **A deleted project is hidden.** `ListProjects` leaves it out unless `include_deleted` is set.
- **A deleted project takes no new work.** Starting a session, setting up or resuming main,
  orchestrator starts, resuming any of its sessions, the project-home tools, Telegram's start
  commands and provisioning the project on a host are refused (`failed_precondition`, naming the
  project and saying to restore it). Its existing sessions stay on disk. Telegram's project pickers
  leave it out.

### Restoring

`RestoreProject` clears the tombstone on every host owning the project and records `restored_at`.
Restoring a live project changes nothing. `CreateProject` for a deleted project's repository
([above](#create-project-behavior)) and `AddProjectToHost` on a host that holds the project's
tombstone restore it the same way.

### A host that missed a delete or a restore

A listing asks each reachable peer for its own rows, tombstones included. For each project the
**newest delete or restore event** across its rows decides whether it is deleted: any event wins over
a row that never saw one, and a delete and a restore at the same instant resolve to deleted. Every
listed row of the project carries that outcome, and the listing host adopts it into its own row when
it is newer — stopping the project's main there when it adopts a delete. A host that was offline
during a delete therefore never brings the project back: the first listing that reaches it heals it.
A peer never provisions a project whose newest event is a delete.

## Cloning at session start

A session start on a host that does not hold the project's checkout clones it first, from the registered
`git_url` or from a peer's, into `{home}/{repos_base}/{name}/`. A clone over SSH asks the operator for a key
passphrase when the key is protected; see [cloning over SSH](clone-ssh-passphrase.md).

The clone, like every child the daemon starts as another OS user, either becomes that user or fails at
once. A daemon that is not root, asked to clone as somebody else, refuses before starting anything, with a
message naming the user it runs as, the user requested, and that a host run by `tddy-supervisor` brokers
such spawns. While a child is being started the daemon log records each step it passes — forked, groups,
gid, uid, exec — with its pid, and a step that does not finish is logged again every five seconds as
`still at <step> after <n>s`. A session-start clone that fails is logged on the host doing the clone.

**The clone is a step of the start.** A streamed start (`StreamStartSession`) reports a **clone** step
(`STEP_CLONE`) before the worktree step, and while it runs, git's own progress as `CloneProgress` events:
the stage in git's words (`Counting objects`, `Receiving objects`, `Resolving deltas`), percent, object
counts, bytes received and throughput. The events are throttled where git runs — at most four a second,
plus every stage change and every 100% — so neither the spawn worker's pipe nor a relayed stream carries
git's every redraw. A start whose project is already on the host reports no clone step. On a host run by
`tddy-supervisor` the supervisor runs the `tddy-git-clone` helper as the session user and streams its
stderr back (`SpawnStreamed`); the daemon parses git's progress from it, so the clone step looks the
same, a failure carries git's own message, and the clone can be stopped.

**No deadline, and no half-written checkout.** A clone takes as long as its repository and network do;
only the operator stopping it (or the client hanging up) ends it early. Git writes into a temporary
sibling of the destination, `<dest>.partial-<uuid>`, which is renamed into place only when git succeeds.
A clone that fails or is stopped removes that directory, and a stopped clone ends git and everything it
started (ssh, index-pack) as one process group. A destination therefore either does not exist or holds a
complete clone, so a later start's "already present" check never mistakes a broken clone for a project. A
failed clone's error carries git's last lines.

## The primary-checkout claim

One live agent session at a time works in a project's primary checkout (`main_repo_path` on the
host that serves it). The primary checkout is the one directory every branch worktree is cut from,
and two agents committing in it at once interleave more than their branches — they interleave the
checkouts themselves.

A start is refused **FAILED_PRECONDITION** when both hold: its agent session would work in a
registered project's primary checkout, and another live session already works there. The refusal
names the holding session's id and display name — "the project's primary checkout \<path\> is held
by session \<id\> ( \<name\> )".

- **How a start reaches the checkout**: a `repo_path` naming it (what the New session modal's Main
  checkout kind sends), or `work_on_selected_branch` selecting the branch the checkout is on, whose
  existing worktree the cut would reuse — the claim is judged by canonical path, so that reuse goes
  through it too.
- **Liveness** comes from `LiveSessions`: a stopped holder holds nothing, and its checkout is free
  until it runs again. Resuming a stopped holder while another session took the checkout is not
  checked at resume (filed debt; `docs/dev/todo/`).
- **A `workspace` session neither takes the claim nor is refused by it**: a shell in the checkout
  is not an agent committing to it, and the daemon did not create the directory for it.
- A home worktree reused by `HEAD` match is not covered (filed debt).

The rule is judged where the worktrees live, beside the branch-ownership check in the start
pipeline, in `tddy-worktree-service`'s `primary_checkout_claim` module; the sessions it scans are
the daemon's own recorded sessions, live or stopped.

## API (ConnectionService)

- `ListProjects` / `CreateProject` — manage projects; `ListProjects` leaves soft-deleted projects out
  unless `include_deleted` is set.
- `UpdateProject` / `DeleteProject` / `RestoreProject` — rename, soft-delete and restore a project on
  every host owning it ([above](#renaming-deleting-and-restoring-a-project)).
- `StartSession` takes **`project_id`** (replaces ad-hoc `repo_path`); the daemon resolves the working directory from the project’s `main_repo_path`.
- `ListSessions` returns `project_id` per session. With `include_starts` it also answers the
  caller's session starts that have not become a listed session, and `DismissSessionStart`
  removes a failed or cancelled one; see
  [background tasks § Session starts run as tasks](background-tasks.md#session-starts-run-as-tasks).

## Session metadata

`tddy-core` `SessionMetadata` includes required **`project_id`**. Spawns pass **`--project-id`** to `tddy-coder`. Older `.session.yaml` files without `project_id` are skipped when listing (breaking change).

## Multi-user daemon (`tddy-daemon`)

The **`tddy-daemon`** binary is the multi-user orchestrator: serves the web bundle, exposes **AuthService** (GitHub OAuth via Connect-RPC), maps authenticated GitHub users to OS users, lists allowed tools and sessions, and spawns **`tddy-coder`** with LiveKit credentials and **`--project-id`** when applicable. **`tddy-coder --daemon`** remains for single-user local use. Service install and paths: [systemd-install.md](systemd-install.md). Connection UX: [Web terminal](../web/web-terminal.md).

## Project-home session

A project has at most one **project-home session** per host, its **main**: a standing,
**read-only**, managed-codebase `claude-cli` session in its own home worktree — a detached
checkout of the project at its trunk ref — pinned first in
the project's group in the session drawer
([Session drawer § Pinned main entry](../web/session-drawer.md#pinned-main-entry)). The project
records which session it is as `home_session_id` on that host's row; `ListProjects` reports it as
`ProjectEntry.home_session_id` (empty = main is not set up). The session is found by that id, never
by scanning for the role.

### Orchestrator sessions

Beside its main a project can run **any number of orchestrator sessions** (role `orchestrator`). An
orchestrator has main's reach — main's placement, read-only guard, launch wiring and tool set — but is
not recorded as `home_session_id` and not pinned. Neither it nor main is ever stopped for idleness
([Session idle and active events](#session-idle-and-active-events)). Every "is this an
orchestrator?" gate asks one predicate, `tddy_changeset::session_metadata::is_orchestrator_role`
(true for `project-home` and `orchestrator`).

- **Requested on `StartSession`** with `session_role: "orchestrator"` — the only role a caller may ask
  for; `project-home` stays the daemon's to grant. It is admitted from a **person**, or from an
  **agent** whose own session holds an orchestrator role. The agent's session is the one its token was
  minted for (the token's `session_id` claim, [session tokens](../../../packages/tddy-github/docs/session-token.md)),
  never a session the request names; an agent token proving no session is refused. Every other
  agent is refused `PERMISSION_DENIED`.
- **Owns a work queue from its start**, as main does: an orchestrator-role start creates the session's
  empty work queue without `with_work_queue` — the one place a role decides anything about work
  queues ([PR stacking § Where a stack lives](../coder/pr-stacking.md#where-a-stack-lives)).
- **Placed as main is**: in its own home worktree — a detached checkout of the project at its
  trunk ref, cut for the session alone under the project's home area
  ([Home worktree](#home-worktree)) — managed, no branch, on this host, after the same refusals as
  main's spec (a placement field → `INVALID_ARGUMENT` naming it; an agent without
  `project_home_main` → `FAILED_PRECONDITION`). `sandbox` is refused too: a jailed session gets none
  of the tool wiring an orchestrator's reach is made of. Its own home worktree is cut at the trunk
  when it starts, and fast-forwarded to it when it resumes.
- **Exec `StartSession`** offers `session_role` as a one-value enum, so main or an orchestrator can
  start one.
- **Git tools refuse a target holding an orchestrator role**: its worktree is that orchestrator's
  own home worktree — every home session has one of its own, and no session commits in another's.
- **The orchestrator link is in the child's first changeset.** A session started by an orchestrator
  records `orchestrator_session_id` / `orchestrator_daemon_instance_id` in the changeset its start
  path first writes, before its agent spawns, so who may answer its prompts is on record from the
  start.
- **A child is told how to report back.** Every session started by an orchestrator on this daemon is
  given guidance naming its orchestrator and one back channel to report its progress and status over
  ([Reporting to the orchestrator](#reporting-to-the-orchestrator)).
- A forwarded tool call from an orchestrator on another host is served as one from main is.

#### Keeping the base fresh

Each home session — main and every orchestrator — works in its **own** home worktree, so no
session's refresh or removal touches another's. It is cut at the trunk when the session starts and
fast-forwarded when it resumes; after that it stays where it was. An orchestrator that plans from
it checks the base itself:

- **`CheckBaseFreshness`** fetches the project's trunk (its integration base ref) and reports the
  caller's home worktree's commit, the remote tip, and how many commits the home is ahead and
  behind.
- **`RefreshHome`** fetches and fast-forwards the caller's home to the tip. It only ever fast-forwards: a home
  with commits of its own is refused and left as it was.
- Both act on the **caller's own** home worktree and take no argument; a worker session is refused.
  Nothing polls the remote: the orchestrator decides when to look.
- **Every start an orchestrator makes records its base.** The start's worktree-ready event carries the
  commit the worktree was cut from and how far behind its upstream that commit was at cut time, and
  `GetSessionStart` reports both. This is reporting only: a start from a stale base is not refused.
  A session started on an existing branch, which is cut from no base, has neither.

`SessionService.EnsureProjectHomeSession(project_id, daemon_instance_id, start?)` owns its lifecycle
and answers `{ session, outcome }`. Without `start` it reaches the recorded main:

| What the project records on that host | Outcome |
|---|---|
| No main | `NOT_FOUND` ("project X has no main session: set one up"); nothing starts |
| A main whose session directory no longer exists | the record is cleared, then `NOT_FOUND` as above |
| A main whose session record cannot be read | `INTERNAL`; the record is kept |
| A stopped main | the home worktree is fast-forwarded to the fetched main branch ref, then the session is resumed — same conversation → `resumed` |
| A running main (the daemon holds a live agent for it — [Session liveness](session-liveness.md)) | returned unchanged → `running` |

With `start` (a `StartSessionRequest`, built by the New-session form's
[main variant](../web/session-drawer.md#main-variant)) it sets main up, or replaces it:

1. **The spec is checked; nothing starts or stops when it is refused.**
   - A `session_role` → `PERMISSION_DENIED`: the role is granted by the daemon, never requested.
   - A placement other than the home worktree on this host — `sandboxed_codebase`,
     `codebase_daemon_instance_id`, `ssh_config_host`, `agent_clone`, `split_agent` →
     `INVALID_ARGUMENT` naming the field. `sandbox` is allowed: a main set up in a jail on this host
     is recorded with `session_role: project-home`, so the daemon's read-only refusal in
     `ExecuteTool` applies to it. Its agent is launched with an ordinary jailed session's tools —
     not the main's `tddy-tools`-only wiring or role prompt
     ([todo](../../dev/todo/2026-10-24-sandboxed-main-needs-session-role.md)).
   - The harness profile named by `agent` is applied, then any session type but `claude-cli` →
     `FAILED_PRECONDITION` naming the type (`tool` for an empty one) and that main could not be kept
     read-only. Only `claude-cli` can enforce managed-codebase mode: Cursor CLI has no tool
     allowlist, and Tool, OpenCode and Muse Code sessions have no managed mode. A profile cannot
     swap a type in after this check.
2. **The daemon places the spec.** It sets `project_id`, `managed_codebase = true` and
   `session_role = project-home`, and clears `repo_path` — the start's provisioning cuts the
   session's own home worktree at the main branch ref and records it in the changeset — along with
   the branch fields (`branch_worktree_intent`, `selected_branch_to_work_on`,
   `new_branch_name`, `selected_integration_base_ref`, `create_remote_branch`,
   `on_branch_conflict`), the stack fields and `daemon_instance_id`. Everything else the spec chose
   is kept: model, provider account, `provider_built_in`, agent, permission mode,
   `dangerously_skip_permissions`, initial prompt, specialized agents, semantic index.
3. **The start is checked as the start path checks it** (model, recipe, provider route), so a
   refused replace leaves the running main running and recorded.
4. **A recorded main is made way for.** A recorded main
   this daemon serves is stopped. It keeps its record and role, so it stays read-only, and is listed
   as an ordinary session from then on — with its own home worktree, to resume in. A main whose
   process outlived a daemon restart is not served, so it is not stopped.
5. **Main starts and is recorded** → `replaced` when a main was recorded, `started` otherwise
   (including after a stale record was cleared). A start that fails past the checks (the agent does
   not spawn) leaves the old main stopped but still recorded, so an ensure without `start` resumes
   it. A started main whose id cannot be recorded is stopped again and the error returned.

A main that existed before the project recorded one (found only by its role) is not adopted: it is
an ordinary, still read-only session, and main is set up once more.

- **Role.** The session's `.session.yaml` carries `session_role: project-home`, and `ListSessions`
  reports it as `SessionEntry.session_role` (empty for every other session). The role is written into
  the session's initial record **before its agent is spawned**, so no moment exists in which the agent
  runs and the daemon reads the session as ordinary. Only the daemon grants it: a `StartSession` or
  `StreamStartSession` that sets `StartSessionRequest.session_role` is refused with
  `PERMISSION_DENIED` and starts nothing.
- **Home worktree.** The session's own: `<worktrees root>/<project_id>/homes/<session_id>`, a
  linked worktree of the project's main repository, **detached** at `main_branch_ref` after
  fetching it. It is isolated from whatever branch the main checkout has, has no commits of its
  own, and is only ever fast-forwarded. A path there that is not that worktree is refused. A
  session placed before sessions had their own home worktrees records the legacy shared one,
  `<worktrees root>/<project_id>/home`; resuming it migrates it to its own — the worktree is
  ensured at the trunk, and its changeset and record are rewritten to name it. The shared home is
  no longer created for new sessions, and an operator clears a leftover one with `git worktree
  remove`.
- **Read-only.** The daemon's `ExecuteTool` and `StreamExecuteTool` refuse, with
  `PERMISSION_DENIED`, every exec tool but `Read`, `Grep`, `Glob`, `ReadLints`, `SemanticSearch` and
  the four [project-home tools](#project-home-tools) for a project-home session, so the guarantee does
  not rest on the agent's allowlist. Claude's native filesystem and shell tools (`Read`, `Write`,
  `Edit`, `MultiEdit`, `NotebookEdit`, `Bash`, `BashOutput`, `KillShell`, `Glob`, `Grep`, `LS`) never
  cross that route, so the claude-cli main is launched with every one of them in `--disallowedTools`:
  its only reach is the `tddy-tools` set the daemon admits.
- **What the agent is offered.** `ExecToolService.ListExecTools` takes a `session_id` and answers the
  set that session's agent is offered, read from the session's own record: the read-only tools plus
  the project-home tools for a project-home session, the catalog without the project-home tools for
  any other. `tddy-tools` asks it on every `tools/list` over every transport (the daemon's HTTP relay
  and unix socket, the sandbox socket — the runner rebinds the question to the jail's own session —
  and LiveKit) and advertises only what the daemon admits. A failed or timed-out ask (10 s) fails
  `tools/list` with an error naming the reason, rather than offering a catalog of its own. The
  co-located claude-cli main is also started (and resumed) with one `--allowedTools` per tool of
  that set, which pre-approves them; it does not restrict — enforcement stays the daemon's.
- **How the main reaches its tools.** The claude-cli main is launched (and resumed) with
  `tddy-tools --mcp` — the deployment's toolchain binary — as its **only** MCP server
  (`--mcp-config <session dir>/claude-mcp-config.json` and `--strict-mcp-config`). Its process
  environment names the main itself (`TDDY_REMOTE_SESSION_ID`) under a credential of its own
  (`TDDY_REMOTE_SESSION_TOKEN`): minted by this daemon from the **verified** caller of the ensure or
  resume, with the 24 h agent lifetime, never the caller's own token; a resume mints afresh. The main also exports `TDDY_REMOTE_SESSION_TOKEN_FILE`, an owner-only `<session dir>/agent-session-token` the daemon keeps renewed ([Claude CLI session § environment](claude-cli-session.md)), so its `tddy-tools send` / `monitor` stay authenticated past 24 h. `TDDY_REMOTE_DAEMON_SOCKET` names
  the agent-tool socket of the main's OS user — Tddy Desktop's one socket, or a server daemon's
  per-user one — which `tddy-tools` prefers over `TDDY_REMOTE_DAEMON_URL`, the daemon's local HTTP
  URL. A main whose user the daemon cannot give a socket (under `tddy-supervisor`, one `users.yaml`
  does not map) is refused at start. Because the main's record holds the home worktree, the daemon runs each call there, under
  the role guard above. A start or resume that cannot mint the credential, or cannot find the
  toolchain's `tddy-tools`, is refused and starts nothing. The main's MCP config and role prompt are
  written into its session directory only when its agent is spawned, so a refused start leaves
  nothing on disk.
- **Role prompt.** The main is launched with `--append-system-prompt-file` naming a prompt in its
  session directory, written on every launch by `project_home_prompt(role)`. One prompt serves both
  roles and opens with what the session is: "this project's main session" (`project-home`) or "one of
  this project's orchestrators" (`orchestrator`). It then says the session sits on a read-only home
  worktree with no shell and no file edits, its goal, who reads it, and how it works:
  - **Its goal is each stack ready to merge to master in the shortest possible time** — every member
    wrapped, ready for review, mergeable and green on its current head — and any blocker on that path
    (a red check, a conflict, a moved base, a stuck or silent child, a pending question, a full disk,
    an unreachable host) is P0, handled before new work starts. What is ready it lands itself, with
    no operator approval: a standalone PR with `gh pr merge --auto --squash`, a stack
    bottom-up with `gh stack merge`.
  - **The operator is only in the orchestrator's session.** No child relies on the operator reading
    its view: every item that waits on the operator is named in the orchestrator's own replies, in a
    closing **Waiting on you** list — which session or PR, what to do, where to do it, since when — or
    one line saying nothing waits. A child's question the operator must answer is put to them there,
    with its options, and the answer is passed back with `AnswerSessionQuestion`.
  - **No approval gates**: children decide where the repo's workflows used to wait for the operator,
    and record each decision in the PR under `## Decisions`; the orchestrator may overrule. Every
    child's brief says the operator is not watching it.
  - **The work queue is the source of truth**: a session is started from a work item
    (`work_item_spawn_session`, or `StartSession` with `work_queue_parent` + `work_item_id`), and the
    item's status, PR and notes are kept current.
  - **The repo's skills define the phases** (`.agents/skills/`: planning vs execution) and which
    session owns each; sessions are started, watched and stopped to match.
  - **Each session's model fits its task** (strong models for planning), taken from context or the
    skills, otherwise asked of the operator under **Waiting on you**.
  - **Every start and steer is checked as acknowledged** — the terminal or activity shows the agent
    began (not blocked on e.g. a trust dialog) and took the message up.
  - **All coding goes through tddy sessions** it starts (`StartSession`, `GetSessionStart`) and follows
    with watches (`CreateSessionWatch`, `WaitSessionWatchEvents`), the transcript and the activity,
    until its watch says it ended.
  - **Every child is asked to report** its progress and status periodically over the back channel its
    launch guidance names (`tddy-tools send`, `--host` cross-host) at a stated interval and on finishing, and the orchestrator reads those reports before asking a child anything.
  - **A child is messaged by its listed `delivery_route`** — native peer, inbox
    (`PostSessionMessage` / `ReadSessionMessages`) or terminal (`SendSessionMessage`).
  - **The base is checked first** (`CheckBaseFreshness`, `RefreshHome`) and `trunk_commit` activities are
    read and passed on to affected children.
  - **Anything out of reach** is a `RequestPathAccess`; session files are given with
    `WriteSessionFile`; the `Lsp*` tools take an optional `root` managed by `AddLspRoot` /
    `RemoveLspRoot` / `ListLspRoots`; a claimed terminal is released with `ReleaseSessionTerminal`.

  The prompt then lists every tool the session is offered, grouped by purpose.
- **Hosts.** A request whose `daemon_instance_id` names another daemon is forwarded to it (as
  `GetWorktreeSnapshot` is); empty or the local instance is answered locally. Each host has its own
  home session for a project.
- **Serialized.** Ensures are serialized on a daemon, and each reads the project's record only once
  it holds its turn, so two concurrent set-ups record one main: one answers `started`, the other
  `replaced`. Deleting main is allowed; the next ensure answers `NOT_FOUND` and clears the record.
  Because main is managed, it opens with the activity sidebar.
- The "running" decision is the live set alone: a main whose recorded pid is alive but whose terminal
  nobody serves is stopped, so ensure resumes it. A main that outlived a daemon restart is held by
  nothing, so a replace leaves its process running beside the new main until it is re-attached.

#### Read reach

An orchestrator-role session's daemon `Read`, `Grep` and `Glob` (not a conversation's) accept
absolute paths and answer for any path inside its **reach**; a relative path still means its own home
worktree. Reach is rebuilt on every call, so a project, a worktree or a grant added since the last
call is in it at once:

- **Every worktree of every tddy project on its host** — what `git worktree list` reports for each
  project's main checkout on this host, its own project's included. Inside another worktree only what
  git lists is readable (tracked and untracked-but-not-ignored files): `.git` and git-ignored paths
  stay hidden, as they do in `ReadSessionWorktree`. `Grep` (`rg`) skips them on its own; `Glob` drops
  them from its matches.
- **Every coding agent's home and chat directories** — the agent spec's `coding_agent.home_dirs`
  (`.claude`, `.cursor`, `.codex`, `.muse`, `.local/share/opencode` in the shipped YAMLs), each under the OS
  user's home and under the agent's persistent tddy home (`<tddyhome>/homes/<key>`, or a `path`
  home). Read as-is. They enter reach only when the daemon has its session-launch registry attached.
- **The session's grants** — `<session_dir>/path-grants.json` (`PathGrantStore`), each a path, a
  mode (`read` / `write`), when it was granted and the agent's reason. A grant lives as long as the
  session and survives a resume. Read as-is. The operator writes them by allowing a
  `RequestPathAccess` (below).

Containment is by path component after symlinks are resolved, so a sibling whose name extends a root
is outside it and a symlink inside reach that points out of it is refused; `..` is refused. A path
outside reach is refused with a message listing the reach and naming `RequestPathAccess`; `Glob` with
an absolute pattern outside reach gets the same refusal. Writes stay refused for orchestrator roles
everywhere but inside a write grant, and a non-orchestrator session's reads stay confined to its own
worktree.

#### Access requests

An orchestrator that needs paths outside its reach asks for them with **`RequestPathAccess { paths,
mode, reason }`**: absolute paths (each grant covers the path and everything under it), `read` or
`write` (write includes read), and why, in its own words. A relative path, an empty list or an empty
reason is refused before anything is asked.

- **Already usable paths are not asked for.** A path the session can already use at that mode — in
  its read reach for `read`, inside a write grant it holds for `write` — is answered at once; only the
  rest go to the operator. A read grant does not answer a write request. The answer is `{ answer,
  paths, in_reach }`: `answer` is `in_reach` when nothing needed asking, otherwise `allowed`, `denied`
  or `unanswered`; `paths` are the ones asked for; `in_reach` the ones that were usable already.
- **The operator is told.** The request is announced as an attention notification — a pending
  question of kind `path_access` — so the drawer, the desktop and Telegram say which session asks, for
  what and why.
- **It is answered in the orchestrator's session pane.** The pane lists the session's waiting
  requests (`ActivityService.ListPathAccessRequests`) with the paths, the mode and the reason, and
  **Allow** / **Deny** (`AnswerPathAccess`). Allow writes a grant per path into the session's grant
  store before the waiting call returns, so the read or write that follows is in reach.
- **The call waits** up to ten minutes. Nobody answering is `unanswered`, and the request leaves the
  list; a call whose caller goes away withdraws its request.
- **Grants are the session's.** They last as long as the session and survive a resume; there are no
  project-wide grants.
- **Writes inside a write grant.** An orchestrator's own `Write`, `StrReplace` and `Delete` (not a
  conversation's) of an absolute path inside one of its write grants is admitted and runs confined to
  that grant, resolved as a read is (symlinks followed, `..` refused). Every other write stays refused,
  the home worktree included.
- Requests are held in memory by the daemon that runs the orchestrator, which is the one serving its
  pane; the two RPCs are not routed to a peer.

#### LSP roots

An orchestrator-role session is offered `LspDiagnostics`, `LspDefinition`, `LspReferences`, `LspHover`
and `LspSymbols` whatever its launch signalled, each with an optional absolute `root`: the worktree the
call queries. No `root` means its home worktree; a root inside its [read reach](#read-reach), or one it
added, is queried as named; any other root is refused with a message naming `AddLspRoot`.

- **`AddLspRoot { root, reason }`** records a root in the session's `<session_dir>/lsp-roots.json` and
  starts loading its index in the background. A root inside reach is added at once; one outside it is
  first put to the operator as a read request, the same request as `RequestPathAccess` with the root as
  its path, and added only on Allow. Adding a root twice keeps the first record.
- **`RemoveLspRoot { root }`** drops a root this session added, with no request; a root it did not add
  is refused. Nothing is stopped explicitly: the index unloads the root's server through its idle
  reaping once no session queries it, so a root another session still uses is never stopped from here.
- **`ListLspRoots`** lists the roots the session added, oldest first.

The roots live as long as the session and survive a resume. A conversation's `Lsp*` calls stay on its
own worktree.

### Project-home tools

The work tools (`work_queue_*`, `work_pr_*`, `work_item_*`) are offered by **work queue access, not
by role**: the session that owns a queue is offered all of them, a session an item of a queue links to
is offered `work_queue_status` and `work_pr_read`, and any other session — an orchestrator that owns
no queue included — none. An orchestrator-role session owns a queue from its start, so main and every
orchestrator have them in practice. See
[PR stacking § PR-management tools](../../coder/pr-stacking.md#pr-management-tools).

The exec tools below give the read-only main its reach over **its own project's** sessions. Only a
session whose record carries the `project-home` role may run them; any other caller is refused with
`PERMISSION_DENIED` naming the role — except that a session that can spawn conversations is offered
and served the four start tools and the two answer tools, for its own project, and
`ReadSessionActivity` for the sessions it started (see [Conversation spawners](#conversation-spawners)),
and that `PostSessionMessage`, `ReadSessionMessages` and each session's own inbox watch are every
role's (see [Messages between sessions](#messages-between-sessions)), and that the four automation
tools answer a session that is not an orchestrator as an `is_error` result naming the rule rather
than a refused RPC (see [Automations](automations.md)).

| Tool | Arguments | Answers |
|---|---|---|
| `ListProjectSessions` | — | `{"sessions": [{session_id, branch, worktree, is_active, agent_status, pending_elicitation, daemon_instance_id, host_label, display_name, delivery_route}], "unreachable_hosts": [{daemon_instance_id, reason}]}`: every other session of the project **on every eligible host**, each with the host it runs on and that host's label as the listing host's roster names it (`null` for a host the roster does not list), the status the web's session list shows, the name it was given (`null` when it has none; see [Session names](../web/session-drawer.md#session-names)), and how it is best messaged (`delivery_route`; see [Sending a session a turn § Which route](#which-route)). A host from before session names lists every session with `null`. A split session's agent half carries the branch its codebase half works on, recorded in its changeset at start, with no worktree of its own. A CLI agent session carries the orchestrator and recipe its changeset records. A host that does not answer is named in `unreachable_hosts`, never silently left out |
| `StartSession` | the `StartSessionRequest` fields the New-session form can send, under their proto names: `session_type` (required), `daemon_instance_id`, `tool_path`, `agent`, `recipe`, `model`, `provider_account_id`, `provider_built_in`, `branch_worktree_intent`, `new_branch_name`, `selected_integration_base_ref`, `selected_branch_to_work_on`, `create_remote_branch`, `initial_prompt`, `permission_mode`, `dangerously_skip_permissions`, `work_queue_parent`, `work_queue_parent_daemon_instance_id`, `work_item_id`, `sandbox`, `managed_codebase`, `sandboxed_codebase`, `codebase_daemon_instance_id`, `ssh_config_host`, `target` (a derived-host id from `DescribeSessionStartOptions.derived_hosts`), `semantic_index`, `specialized_agents`, `attachments` (host documents), `display_name` (the session's name: one line, at most 80 characters; refused for a tool session type) | `{"start_id", "task_id", "daemon_instance_id"}` at once (see [Asynchronous session start](#asynchronous-session-start)); the start's outcome is a session started in the project as the caller's user, on this host or the eligible host `daemon_instance_id` names; the daemon that creates it records the home session in its changeset as `orchestrator_session_id`, with the home session's host as `orchestrator_daemon_instance_id`. See [StartSession](#startsession) |
| `DescribeSessionStartOptions` | `daemon_instance_id?`, `session_type?`, `agent?`, `provider_account_id?` | the choices a `StartSession` on that host can make, from the RPCs the New-session form fills its pickers from. See [Start options](#start-options) |
| `ReadSessionWorktree` | `session_id`, `path` (relative; empty for the root), `daemon_instance_id?` | a file's text (`content`, `truncated`, `byte_size`) or a directory's `entries`, through the same worktree reader as the Code pane |
| `DiffSessionWorktree` | `session_id`, `daemon_instance_id?` | `{session_id, base_ref, diff}`: the worktree's diff against its integration base (the session's recorded base, else the project's main branch ref), including uncommitted and untracked files. Taken over a temporary index; the worktree's own index is never written |
| `ListWorktrees` | `cursor?`, `limit?` (50 by default, at most 200), `daemon_instance_id?` | `{worktrees, total, next_cursor, has_more, clamped_to?, sizing: {done, total}}`: the project's worktrees on that host as the **Worktrees screen** shows them — each row carries the screen's `WorktreeRow` fields (`disk_bytes` absent when never sized) — in the screen's order: largest first, never-sized last, then by name. Pages resume after the last row by sort position, so a size that changes between pages neither repeats nor skips a row; a cursor the tool did not issue is refused, and a larger `limit` is clamped with `clamped_to` saying so. `sizing` counts the rows not being sized, of all of them. Starts no size calculation |
| `GetWorktree` | `path` (as `ListWorktrees` lists it), `daemon_instance_id?` | `{worktree, session_id}`: that row, and the session on that host whose worktree it is (`null` when none). A path that is not one of the project's worktrees is refused naming it |
| `ReadSessionActivity` | `session_id`, `daemon_instance_id?`, `cursor?`, `limit?`, `statuses?` (`running`, `completed`, `error`; all when empty) | `{items, next_cursor, has_more, clamped_to?, pending_question, display_name}`: the session's tool calls (`agent-activity.jsonl` records, each with its `log_seq`), in log order, after `cursor`, the question it waits on, or `null`, and the name it was given, or `null`. See [Following a session](#following-a-session) |
| `ReadSessionTranscript` | `session_id`, `daemon_instance_id?`, `cursor?`, `limit?`, `direction?` (`newest_first` (default) or `from_cursor`), `tool_call_id?` | `{items: [{seq, kind, text, tool_call_id, truncated}], next_cursor, has_more, clamped_to?}`: the frames the web's Activities view pages (`GetAcpReplayPage`), each text cut at 4096 bytes and marked `truncated`; with `tool_call_id`, `{tool_call_id, raw_input, raw_output}` whole instead (`GetAcpToolCallDetail`). See [Following a session](#following-a-session) |
| `TerminateSession` | `session_id`, `daemon_instance_id?` | `{session_id, signal: "SIGTERM"}`: what the web UI's **Terminate** does — `SignalSession` with SIGTERM to the session's process on its host. The session's record, worktree and branch are kept, so it can be resumed; deleting them is the UI's separate Delete, which is not offered. A session whose process has already ended (or that records none) is refused as an `is_error` result saying so. See [Terminating a session](#terminating-a-session) |
| `RefreshWorktreeDiskUsage` | `path?` (as `ListWorktrees` lists it; every worktree when empty), `daemon_instance_id?` | `{queued}`: what the Worktrees screen's **Refresh** does — queues the background size walk (`WorktreeSizeCalculator`, two walks at a time) for one worktree or all of the project's, and answers at once. Progress is read with `ListWorktrees` (`sizing {done, total}`, the screen's "{done} of {total}") or `GetWorktree` (`size_status`: `calculating` until cached). A path not in git's worktree list is refused naming it. No ledger of its own: the calculator's persisted per-path state is the record |
| `ReadSessionTerminal` | `session_id`, `styles?`, `region? {row, col, rows, cols}`, `daemon_instance_id?` | `{lines, cursor: {row, col, visible}, cols, rows, offset}`: what the session's **main** terminal shows right now, as text — the visible rows of the screen it is on (the alternate screen while a full-screen TUI runs), each with trailing whitespace trimmed, and the cursor, zero-based. `offset` is the position in the terminal's output stream the text corresponds to: the same sequence point a reconnecting browser's snapshot carries. Text only, no scrollback, unless `styles: true` adds `styles` and `highlighted_rows`; `region` reads one box. Reading sends no input, takes no control lease and disturbs no attached screen. A session with no live terminal, or whose terminal has not reported its size, is refused naming why. See [Reading a terminal](#reading-a-terminal) |
| `ClaimSessionTerminal` | `session_id`, `daemon_instance_id?` | `{holder}`: takes the session's terminal control lease for the screen `project-home:<home session id>`, stealing it from whoever holds it, as a browser's claim with `steal` does — the change is broadcast, so an attached browser drops to watch-only and names the new holder. The control token stays on the host that owns the terminal and is never returned. Control stays this home's until a person claims it in the browser or the home gives it back with `ReleaseSessionTerminal`. See [Typing into a terminal](#typing-into-a-terminal) |
| `ReleaseSessionTerminal` | `session_id`, `daemon_instance_id?` | `{released: true}`: gives back the lease this home session's `ClaimSessionTerminal` took, leaving the session uncontrolled — the change is broadcast, so a browser can take control without stealing. For this home's own claim only: a terminal it never claimed, or whose lease another screen has taken since, is refused naming why, and nothing changes. See [Typing into a terminal](#typing-into-a-terminal) |
| `SendSessionKeys` | `session_id`, `daemon_instance_id?`, `text?`, `keys?` | `{sent_bytes, echo_seen?}`: types `text`, then — once the application has echoed it — each named key in order, into the session's **main** terminal while this home session holds its lease. `echo_seen` is answered when keys followed text: `false` means no echo came within 5 s and the keys were pressed anyway. Refused, naming the holder, when it does not, and nothing is sent. See [Typing into a terminal](#typing-into-a-terminal) |
| `AnswerSessionPermission` | `session_id`, `request_id`, `option_id` or `cancelled`, `message?`, `daemon_instance_id?` | `{session_id, request_id, answered_by, option_id, cancelled, at_unix_ms}`: answers the Claude permission prompt a session this caller started is waiting on, as `ReadSessionActivity`'s `pending_question` shows it. `option_id` is `allow_once`, `reject_once` (with `message` saying why), or `allow_always` when Claude suggested a rule; `cancelled` leaves the prompt to the person at its terminal. Only the target's orchestrator may answer, and the first answer wins. See [Answering a permission prompt](#answering-a-permission-prompt) |
| `AnswerSessionQuestion` | `session_id`, `request_id`, `answers: [{question_index, selected, other?}]`, `daemon_instance_id?` | `{session_id, request_id, answered_by, answers, at_unix_ms}`: answers the `AskUserQuestion` a session this caller started is waiting on, as `ReadSessionActivity`'s `pending_question` shows it. Each answer names a question by index, the option labels chosen and, optionally, free text. Only the target's orchestrator may answer, the answers are checked against the question as asked, and the first answer wins. See [Answering a question](#answering-a-question) |
| `SendSessionMessage` | `session_id`, `text`, `daemon_instance_id?` | `{session_id, delivered_via, echo_seen?}`: gives a running session's agent one new turn, delivered the way its agent spec's `turn_input` declares (`terminal_paste`: pasted into the **main** terminal, then, once the agent has echoed the paste, the submit key). A `terminal_paste` answers `echo_seen`: `false` means no echo came within 5 s and the submit key was pressed anyway. Takes **no** control lease. Refused, with nothing typed, for an agent that declares no `turn_input` (naming it), a stopped session (naming `ResumeSession`), and one waiting on a permission prompt or question with a `request_id` to answer (naming the answer tool); a session merely waiting for input after its turn is delivered to. See [Sending a session a turn](#sending-a-session-a-turn) |
| `ResumeSession` | `session_id`, `message?`, `daemon_instance_id?` | `{session_id, outcome, echo_seen?}`: `resumed` — what the web UI's **Resume** does, then `message`, if any, as the resumed agent's first turn once its terminal has drawn, pasted and submitted as `SendSessionMessage` does (`echo_seen` is answered when a message was pasted) — or `running` for a session already running, which is left alone. See [Sending a session a turn](#sending-a-session-a-turn) |
| `PostSessionMessage` | `to_session_id`, `text`, `reply_to?` | `{message_id, to_session_id, sent_at_unix_ms}`: sends another session of the project a message it reads when it next looks — nothing is typed into its terminal. Offered to **every** session role. Who may be addressed is the rule of [Messages between sessions](#messages-between-sessions); the text is non-empty and at most 8 KiB |
| `ReadSessionMessages` | `after_message_id?`, `limit?` (50 by default and at most) | `{messages, lost, has_more}`: the messages addressed to the caller that it has not read yet, oldest first, each once; answering them advances its inbox position. See [Messages between sessions](#messages-between-sessions) |
| `WriteSessionFile` | `name`, `content` | `{name, size_bytes, modified_unix_ms, attachment}`: writes a text file (at most 1 MiB; `name` one flat file name, at most 128 bytes, no `/`, no `..`, no leading `.`) into the caller's **own** session's files, replacing one of that name. `attachment` is the entry to put in `StartSession`'s `attachments[]` to hand the file to the session it starts, which gets a copy. Orchestrator roles only; see [Session attachments § Session files an orchestrator writes](../coder/session-attachments.md#session-files-an-orchestrator-writes) |
| `ListSessionFiles` | — | `{files: [{name, size_bytes, modified_unix_ms, attachment}]}`: the caller's session files, by name |
| `CheckBaseFreshness` | — | `{trunk_ref, home_commit, remote_tip, ahead, behind, fetched_at_unix_ms}`: fetches the project's trunk from its remote, then reports where the caller's own home worktree stands against the tip — `behind` is what landed since its commit, not since the last fetch. Orchestrator roles only; see [Keeping the base fresh](#keeping-the-base-fresh) |
| `RefreshHome` | — | the same answer after fetching and fast-forwarding the caller's home worktree to the trunk tip. A home with commits of its own is refused, the error naming where it stands, and left untouched. Orchestrator roles only |
| `WaitProjectNotifications` | `cursor?`, `timeout_ms?` (at most 20000, the default), `started_by_me?`, `daemon_instance_id?` | `{items, next_cursor, has_more, timed_out, lost?}`: returns at once when the project's notification log holds records after `cursor`, otherwise holds until one arrives or `timeout_ms` passes. Without a cursor it waits for the next new record. See [Waiting for notifications](#waiting-for-notifications) |
| `ReadProjectNotifications` | `cursor?`, `limit?` (50 by default, at most 200), `started_by_me?`, `daemon_instance_id?` | `{items, next_cursor, has_more, clamped_to?, lost?}`: up to `limit` records after `cursor`, oldest first, without waiting; without a cursor, the newest page. See [Waiting for notifications](#waiting-for-notifications) |
| `CreateSessionWatch` | `session_ids?`, `started_by_me?`, `kinds?`, `activity?`, `ttl_seconds` (required, 1 to 86400), `wake_when_idle?` (default `false`) | `{watch_id, session_ids, started_by_me, kinds, activity?, wake_when_idle, created_at_unix_ms, expires_at_unix_ms}`: a watch over the sessions it names, or every session the caller started, for the kinds named (every kind when none: `question`, `permission`, `turn_finished`, `waiting_for_input`, `agent_notification`, `ended`, `message`, `trunk_commit`, `work_queue`, `github_pr`, `activity`, `codebase_connection`, `host`, `became_idle`, `became_active`). A cross-host session whose host cannot be followed does not fail the watch: the refusal is recorded as the session's own `codebase_connection` record, and the follow is retried on each renew. The kind `message` alone with no session selected is the caller's inbox watch — the one watch a session that is not an orchestrator may hold. `activity` narrows kind `activity` (`tool_names`, `statuses`, `text` — a regular expression matched per line over a call's input and output, `paths` — path prefixes); every field given narrows further, an omitted one matches everything, and a `text` that is no regular expression refuses the watch. See [Watching sessions](#watching-sessions) |
| `ListSessionWatches` | — | `{watches}`: the caller's live watches, each with its filter, expiry and how many matched events wait (`waiting`) |
| `RenewSessionWatch` | `watch_id`, `ttl_seconds` (required, 1 to 86400), `wake_when_idle?` | the watch, expiring `ttl_seconds` from now; `wake_when_idle` turns its idle wake on or off, kept when omitted |
| `CancelSessionWatch` | `watch_id` | `{watch_id, cancelled: true}`: the watch ends; nothing more is delivered for it |
| `WaitSessionWatchEvents` | `watch_ids`, `ack_seq?`, `stream_id?`, `timeout_ms?` (default 60000, at most 1800000), `max_events?` (default 1, at most 50), `settle_ms?` (default 0, at most 5000), `kinds?`, `session_ids?`, `activity?` | `{stream_id, events, lost, ended, next_ack_seq, wait_id, other_wait_ids, replaced, stopped?}`: the next batch of what the caller's watches matched and the call picks, held until it holds `max_events`, `settle_ms` after its first event, or `timeout_ms` passes; what it does not pick stays pending. Each event is `{seq, watch_ids, kind, session_id, session, summary, request_id?, record}`, its `summary` worded as a wake words it. A watch's position advances only past what the `ack_seq` a later call presents acknowledges. The stream **is a wait** (`wait_id` is the `stream_id`): `other_wait_ids` are the caller's other pending waits, `replaced` the waits this one took watches over from, and `stopped` the wait's end — `timed_out` when the window passed with nothing to hand (call again to keep waiting), or `cancelled_by_user {os_user}`, `stopped_by_agent`, `replaced {by_wait_id}` when it was ended, in which case the wait is over. `activity` narrows this call's activity events further than the watch's own filter — the two are intersected; a `text` that is no regular expression refuses the wait. See [Watching sessions](#watching-sessions) |
| `ListSessionWaits` | — | `{waits}`: the caller's pending waits, each `{wait_id, watch_ids, session_ids, kinds, started_at_unix_ms, deadline_unix_ms}` — every `WaitSessionWatchEvents` stream it holds open, what it waits on, since when, and when its current call's window ends |
| `StopSessionWait` | `wait_id` (required) | `{wait_id, cause, other_wait_ids}`: the wait's held call returns at once, answered `stopped` with cause `stopped_by_agent`, and the ids of the caller's waits still pending |
| `CreateAutomation` | `name`, `trigger` (`{"kind":"cron","expression"}`, `{"kind":"interval","every_secs"}` or `{"kind":"event","kinds","session_ids","delay_secs"?,"cancel_on"?}`), `action` (`{"kind":"send_turn","session_id","text"}`, `{"kind":"post_message",…}`, `{"kind":"stop_session","session_id"}` or `{"kind":"resume_session","session_id","text"?}`), `enabled?` (default `true`) | the automation, with its first run computed: a cron trigger at its next local-time match, an interval one period from now, an event trigger with no run until an event arms it. An unknown kind, an unparsable expression, an interval outside 60..604800, an unknown or excluded event kind, no event `kinds` or `session_ids`, a `delay_secs` above 86400, an empty or oversized `text`, and a target or watched session that is not a session of the caller's project on this host are each refused naming the problem; so is a 33rd automation of the project. See [Automations](automations.md) |
| `ListAutomations` | — | `{automations}`: the project's automations on this host, oldest first, each with its trigger, action, creator and run state (`next_run_at_unix_ms`, `last_run`, `pending`, `armed`). See [Automations](automations.md) |
| `UpdateAutomation` | `automation_id` (required), any of `name`, `trigger`, `action`, `enabled` | the automation. A changed trigger is re-anchored at now and its next run recomputed; a changed target, or disabling, drops a pending run; a changed event trigger's watched sessions are re-checked against the project. Any orchestrator of the project may update one another created. See [Automations](automations.md) |
| `DeleteAutomation` | `automation_id` | `{automation_id, deleted: true}`. An unknown id, or another project's, is refused naming it. See [Automations](automations.md) |
| `ListMetricSeries` | `from?`, `to?`, `prefix?` | `{"series": [{name, labels, kind: "gauge"\|"counter", unit, first, last}]}`: the metric series this host recorded in the range, sorted by name then labels, each with its first and last sample time there (RFC 3339, UTC). The range defaults to the last 24 hours; `prefix` narrows by name. Times are RFC 3339 or relative (`-30m`, `-2h`, `-1d`). Orchestrator roles only. A host that records no metrics refuses both metrics tools naming why. See [Resource history § Reading the history](daemon-settings.md#reading-the-history--the-orchestrators-metrics-tools) |
| `QueryMetric` | `series` (required), `labels?`, `from` (required), `to?`, `step_secs?`, `aggregate?` | `{series, labels, aggregate, step_secs, points: [{at, value}], truncated}`: one series' points over the range, oldest first, at most 1,000 — `truncated: true` says when the cap bit, and the caller widens `step_secs`. With `step_secs` the points are folded per step by `aggregate`: `avg` (default), `min`, `max`, `last`, or `rate` (the per-second increase; counters only). Labels match exactly — a series whose labels differ is another series. A series the store does not hold in the range is refused naming it. Orchestrator roles only. See [Resource history § Reading the history](daemon-settings.md#reading-the-history--the-orchestrators-metrics-tools) |
| `NotifyOperator` | `title`, `body_markdown`, `level?` (`info` (default), `success`, `warning`, `error`), `sound?` | `{published: true}`: notifies the operator in the agent's own words, as `tddy-tools notify` does for a session with a shell — one `AGENT` attention notification on every surface (Telegram, the desktop). The title is 1 to 200 characters after trimming and the body at most 2,000; either over its limit, or an unknown `level`, is refused saying why, never truncated. No session argument: the daemon publishes for the calling session alone, with the `hook_token` its `.session.yaml` records, through `ActivityService.ReportOperatorNotification` in process; the token never appears in the answer. A main that is not `claude-cli` / `cursor-cli`, or records no hook token, is refused naming the tool and why. See [Session notifications § A session with no shell](session-notifications.md#a-session-with-no-shell-notifyoperator) |
| `SetSessionMark` | `session_id`, `mark` (`paused`, `blocked`, `done` or `none`), `note?`, `daemon_instance_id?` | `{session_id, mark, note, set_by, at_unix_ms}`: records the mark in the session's `.session.yaml` (`orchestration_mark`), listed as `SessionEntry.orchestration_mark` and shown as a badge on the session's drawer row, the note on hover. `paused` also stops the session, as `TerminateSession` does; any resume clears a `paused` mark. `blocked` and `done` only mark. `none` removes the mark |
| `RenameSession` | `session_id`, `display_name`, `daemon_instance_id?` | `{session_id, display_name}`: what the web UI's rename does — records the name in the session's `.session.yaml` (`display_name`), from then on its label on its drawer row and its Telegram alerts, and what `ListProjectSessions` and `ReadSessionActivity` report. Trimmed; an empty `display_name` clears it (answered as `null`); over 80 characters or with a control character is refused saying why, before anything is written. A running session keeps running. See [Session names](../web/session-drawer.md#session-names) |
| `DeleteSession` | `session_id`, `daemon_instance_id?` | `{session_id}`: what the web UI's Delete does — the session's record, worktree and process are removed. A running session is refused: stop it first |
| `ClearWorktree` | `path` (as `ListWorktrees` lists it), `daemon_instance_id?` | `{path}`: what the Worktrees screen's Clear does — untracked and ignored files are removed; tracked files, commits and the worktree stay. Refused while a session owning the worktree is active |
| `DeleteWorktree` | `path` (as `ListWorktrees` lists it), `daemon_instance_id?` | `{path}`: what the Worktrees screen's Delete does (`git worktree remove`); the branch is kept. Refused while a session owning the worktree is active, for a worktree with uncommitted changes (naming `CommitSessionWorktree` and `StashSessionWorktree`), and for a home worktree of the project — the legacy shared one or any session's own — whoever calls |
| `RestoreWorktree` | `session_id`, `daemon_instance_id?` | `{session_id, worktree_path}`: what the Worktrees screen's Restore does — the session's deleted worktree is cut again from the base it recorded. Addressed by `session_id`, since a deleted worktree is no longer listed. Refused while that session is active |

- **Targets.** A target is a session id in the caller's project, on the host the
  optional `daemon_instance_id` argument names (as `ListProjectSessions` reports it; empty or absent
  is the caller's own host). Another project's session, the home session itself and an unknown id
  are refused as an `is_error` result naming why ("another project", …). A session without a
  worktree — the agent half of a split session — is a target for the tools that act on the agent
  (terminal, activity, transcript, messages, answers, terminate, delete, marks), which run where
  the agent runs. The worktree tools (read, diff, restore and the git tools) act on a split
  session's codebase half: named with the agent half's id and no host, they are forwarded to the
  codebase half on its host and answer with that session's id. A session with neither a worktree
  nor a codebase half is refused by the worktree tools as having no worktree.
- **Paths.** An absolute path, one climbing above the worktree, or one resolving through a symlink to
  outside it is refused as an `is_error` result naming "outside the worktree". A base ref that git
  would read as an option is refused too.
- Every call is appended to the home session's tool-call log, as any exec tool is.
- **Worktrees.** `ListWorktrees` and `GetWorktree` read the same snapshot the Worktrees screen's
  `StreamWorktreeStats` opens with, from the daemon's one size calculator, so the tool and the screen
  cannot disagree. Clear, Delete and Restore are offered as `ClearWorktree`, `DeleteWorktree`
  and `RestoreWorktree` (see the table above). **Known
  limitation:** the name tie-break mirrors the browser's `localeCompare` for ASCII names (case-insensitive,
  lowercase first on a case-only difference, punctuation before digits before letters); for non-ASCII
  names it is an approximation and may order equal-sized worktrees differently from the screen.
- **Across hosts.** A target tool call (read, diff, the two worktree tools, `DescribeSessionStartOptions`, the two follow tools, `TerminateSession`, `RefreshWorktreeDiskUsage`, `ReadSessionTerminal`, `ClaimSessionTerminal`, `SendSessionKeys`, `ReleaseSessionTerminal`, `SendSessionMessage`, `ResumeSession`, `AnswerSessionPermission`, the two notification tools, `SetSessionMark`, `RenameSession`, `DeleteSession`, `ClearWorktree`, `DeleteWorktree`, `RestoreWorktree`, every git tool) naming another host is
  forwarded whole to that host over the peer forward and runs there unchanged: that host's path
  containment, activity gate and push identity apply. The host receiving it does not hold the calling
  session, so it confirms the caller **at the daemon that owns it**: it asks the daemon that
  forwarded the call first — the transport's `daemon-<id>` sender identity names who is asked first and
  nothing more — and, when that daemon does not confirm the caller, every other eligible daemon at once,
  `ListSessions` with the caller's token each. It serves the call on the first row an owner reports about
  itself — the session with the `project-home` role — and takes the project from that row; a row a daemon
  reports for another daemon is never believed. The whole confirmation is bounded at half this daemon's
  peer-forward timeout (at least 1 s), so the refusal arrives before the caller's own forward gives up,
  and it names the daemons that did not answer in time: *tool X is refused: no daemon confirms session S
  as a project-home session; no answer within N s from: a, b*. An ordinary session that
  addresses a request at another host itself is refused there with `PERMISSION_DENIED`. A forwarded
  call is served for that host only — its listing does not fan out and it cannot name a third host —
  so a call travels at most one hop.

### StartSession

`StartSession` offers what a person can choose in the web UI's New-session form, so an orchestrator
can start any session a person can.

- **Arguments are the request's own fields.** Every `StartSessionRequest` field is exactly one of: an
  argument, a field the caller's context fills (`session_token`, `project_id`, `on_branch_conflict`,
  `orchestrator_session_id`, `orchestrator_daemon_instance_id`), or a field the tool withholds with a
  stated reason (`repo_path`, `claude_args`, `requested_session_id`, `agent_clone`, `split_agent`,
  `github_source`, `session_role`). An argument the tool does not offer — a role among them — is
  refused by name. Two parity tests hold this: one against the compiled-in proto descriptor, one
  against every key the form's request builder can send.
- **The schema states the closed choices.** `session_type` (the session types the daemon declares,
  [Session types are declared](session-agent-roster.md#session-types-are-declared), plus
  `workspace`), `permission_mode`, `branch_worktree_intent` and an attachment's `scope` are enums; `daemon_instance_id` lists `""`
  (this host) and every eligible host, and `recipe` every workflow recipe the daemon supports, as the
  daemon answers `ListExecTools`. `if`/`then` blocks make `model` required for the harnesses that need
  one and `selected_branch_to_work_on` required with `work_on_selected_branch`.
- **`effort`** is a free string, as `model` is: levels are per agent, so the schema cannot enumerate
  them, and `effort_levels` in [Start options](#start-options) lists them. A level the agent does not
  declare is refused ([Claude CLI session § Effort](claude-cli-session.md#effort)).
- **`target` names a derived host by id.** Its value is an `id` from
  `DescribeSessionStartOptions.derived_hosts` — an SSH alias or a Coder workspace the host
  reaches — never a target the agent composes. The daemon resolves it for the caller (the
  calling session's token names whose Coder account is read) into the host's parent daemon
  and its `SessionTarget`: the session starts on the parent, its agent runs on the derived
  host, and its worktree is created there. An unknown id is refused naming the listed ids;
  an unusable host is refused with its reason. Empty runs the agent on the host itself, and
  `target` excludes `ssh_config_host` (which keeps the agent on the host and puts only the
  worktree on an SSH target). Only explicit `Host` entries count as SSH aliases — a wildcard
  such as `Host coder.*` is not an alias; the Coder workspaces it would reach are listed
  under `derived_hosts` with their state.
- **A branch another session owns is refused**, naming the branch and its owner; it is never
  suffixed (`on_branch_conflict` is always `reject`).
- **Across hosts.** A start naming another host takes the daemon's own start path, which forwards it
  there; that host creates the session and records the orchestrator in it.
- **Known limitations.**
  - A session of a type declared with the `tddy_coder` launch (`tool`) started with an orchestrator
    is refused with `FAILED_PRECONDITION`: its changeset is written by its own `tddy-coder` process, which does not
    record one.
  - The agent's client registers its MCP tools before it asks the daemon, so the schema it sees names
    hosts, recipes and session types as free strings; the daemon refuses a host it cannot route to, a
    recipe it does not support, and a session type it does not declare (`DescribeSessionStartOptions`
    lists the declared ones).
  - The orchestrator is written into the changeset after the start returns, not in the changeset the
    session type first writes.

### Asynchronous session start

`StartSession` returns **at once** with a handle, `{"start_id", "task_id", "daemon_instance_id"}`,
instead of waiting for the clone, the worktree and the agent. It opens the streamed start
(`StreamStartSession`, forwarded to the host the arguments name), waits for the start to name its
task (`StartTaskStarted`), and returns. A start refused before it begins (a branch another session
owns, an invalid option) is the tool's `is_error` result naming why, not a handle.

| Tool | Arguments | Answers |
|---|---|---|
| `GetSessionStart` | `start_id` | the start's record: `state` (`running`, `succeeded`, `failed`, `cancelled`), its current `step` `{step, status, detail?}` (`detail` only when the step says what it waits on — `key_unlock`'s `waiting for the passphrase of <key> on <machine>`), `clone_progress` `{stage, percent}`, and once it succeeded its `session_id`, `branch`, `worktree`, `display_name`, `base_commit` and `base_behind` (as the host running it lists them; for a split session, its codebase half's branch and worktree as the codebase host lists that half; `display_name` is `null` for an unnamed session; `base_commit` is the commit the worktree was cut from and `base_behind` how many commits its upstream was ahead of it when it was cut, both `null` for a start that cut from no base — see [Keeping the base fresh](#keeping-the-base-fresh)), or once it failed or was cancelled, `error`; and `remote_calls`, the start's log of what it ran on a target (see below) |
| `CancelSessionStart` | `start_id` | returns at once; the start's host is sent `CancelTask` (locally, or forwarded to the peer running it), and the record reads `cancelled` once the stream has ended. A start that is no longer running is refused naming its state |

- **The start ledger.** A background consumer on the orchestrator's host drains the start's stream
  into a record at `<home session dir>/artifacts/session-starts/<start_id>.json`
  (`packages/tddy-tool-engine/src/start_ledger.rs`). The record outlives the task registry's
  five-minute retention, and a start forwarded to another host is followed the same way, since the
  forwarded stream relays the peer's events.
- **What a start ran on a target.** A start on a target (an SSH alias or a Coder workspace)
  lists every command it ran there in `remote_calls`, oldest first, at most 50 (the oldest dropped):
  `{host, command, duration_ms, outcome, exit_code, stderr_tail}`. `outcome` is `exited` (with
  `exit_code`), `timed_out`, `unreachable` or `attached` — the agent launch call, settled once its
  agent was judged started while the call keeps running as the agent's terminal; `stderr_tail` is
  kept for a call that failed. The
  command is the caller's own, never a transport's wrapper, cut to 200 characters; neither it nor the
  stderr tail ever carries a credential (the user-info of a `scheme://user:password@host` URL reads
  `***`, and the value of an assignment whose name names a secret — it contains `TOKEN`, `SECRET`,
  `PASSWORD` or `PASSPHRASE`, or ends in `KEY` — reads `***` while the name stays). Each call advances `updated_at_unix_ms`, so a slow command and a hung one read differently.
  A one-shot past its deadline fails naming its command
  (`` `<command>` gave no answer within 60s; the command was stopped ``).
- **What a failed start left behind.** `branch` and `worktree` are recorded as soon as the start
  cuts its worktree on a target, and stay on the record when the start then fails or is cancelled,
  or succeeds without a session listing to read them from.
- **A restart.** The first time a daemon loads a home session's ledger, a record still `running` —
  one an earlier daemon was draining when it stopped — is marked `failed: daemon restarted during
  the start`.
- Tool, sandboxed and stack-child starts emit no steps, so their record reads `running` with no
  step until the outcome
  (`docs/dev/todo/2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md`).
- A cancelled start removes what it created, including the branch it cut; see
  [Background tasks § Session starts run as tasks](background-tasks.md#session-starts-run-as-tasks).

### Conversation spawners

A session whose recipe gives it the conversation-spawn capability (today `grill-me`) is an
orchestrator too, limited to starting sessions:

- **Offered the four start tools and the two answers.** `StartSession`, `GetSessionStart`,
  `CancelSessionStart`, `DescribeSessionStartOptions`, `AnswerSessionPermission` and `AnswerSessionQuestion` are added to its `ListExecTools` set (`SessionToolRole::ConversationSpawner`)
  and served to it, with `project_id` fixed to its own project and itself as the orchestrator. The
  other project-home tools are still refused to it; an ordinary session is offered none of them.
- **Reads the sessions it started.** `ReadSessionActivity` is offered too, so the spawner can read
  the `request_id` its answer tools need. It is served only for a target whose changeset names the
  spawner as `orchestrator_session_id`; any other target — one it did not start, one with no
  readable changeset, or a call naming no valid `session_id` — is refused as `PERMISSION_DENIED`,
  naming the spawner and that it may read only the sessions it started. The caller's role is read
  once, from its own record, and the same read decides the scope. **This host only**: a child on
  another host has no changeset here and a forwarded call is refused by the peer, which confirms
  only project-home callers
  ([TODO](../../dev/todo/2026-10-29-spawner-read-scope-is-same-host-only.md)).
- **`spawn_conversation` is the same start.** The agent's `spawn_conversation` tool (MCP and
  `tddy-tools spawn-conversation`) takes `StartSession`'s arguments and runs the very start
  `StartSession` runs: it begins on the streamed start path (forwarded to the host the arguments
  name), is recorded in the orchestrator's own start ledger, and answers at once with
  `{"start_id", "task_id", "daemon_instance_id"}`. `spawn_conversation_status` /
  `tddy-tools spawn-conversation-status` read the ledger record (`GetSessionStart`'s answer) and
  `spawn_conversation_cancel` / `tddy-tools spawn-conversation-cancel` cancel it
  (`CancelSessionStart`'s). A start the form would refuse (a CLI session without a model, a branch
  another session owns) is refused in place of a handle.
- **Authentication.** The start authenticates as the orchestrator's own session token — the one its
  start recorded — so a start on another host and its cancel carry it. A session holding no token
  starts nothing.
- **No defaults inherited.** A `claude-cli` conversation names its own `model`; the orchestrator link
  is `orchestrator_session_id`, not `work_queue_parent`.
- **Known limitation.** A spawner's tool call forwarded from a host that does not hold the session is
  refused: the owning daemon's `ListSessions` row carries the role, not the recipe, so the capability
  cannot be confirmed there
  ([TODO](../../dev/todo/2026-10-26-forwarded-conversation-spawner-is-refused-the-start-tools.md)).

### Start options

Several `StartSession` choices depend on the host and on one another, and the form fetches them live.
A schema frozen when the agent registers its tools would go stale, so `DescribeSessionStartOptions`
answers them on demand, each from the RPC the form calls, on the host `daemon_instance_id` names
(forwarded whole to another host, as the target tools are):

| Field | Source (as the form reads it) |
|---|---|
| `daemon_instance_id` | the host that answered |
| `agents` `[{id, label}]` | `CatalogService.ListAgents` |
| `session_types` `[{id, label}]` | the session types the host's tool files declare (`workspace` is startable besides, and declared by nothing) |
| `models` `{default, choices: [{id, label}]}` | `AccountsService.ListProviderAccountModels` when `provider_account_id` is named (the first preselected); else `CatalogService.ListAgentModels` for `agent`, or for `session_type` when it is a coding agent's |
| `provider_routes` `[{account_id, label, preset, supported, reason}]` | `AccountsService.ListProviderRoutes` for the harness: a coding agent's `session_type`, or the `agent` of any other session type (a `workspace` session runs none); `warp-cli` has none |
| `effort_levels` `[{session_type, default, levels}]` | each declared session type whose coding agent's spec has an `effort` slot (`CatalogService.ListAgents` serves the same as `AgentInfo.effort_levels` / `default_effort`); a type missing from it takes no effort |
| `ssh_config_hosts` | `HostService.ListSshConfigHosts` |
| `derived_hosts` `[{id, label, kind, parent_daemon_instance_id, usable, unusable_reason}]` | `HostService.ListDerivedHosts` on the described host: its SSH config aliases and the caller's Coder workspaces, each startable by naming its `id` as `StartSession`'s `target`. `usable` means *listed as startable* (an SSH alias always; a Coder workspace when it is running and the daemon has the `coder` CLI), never a probe: a usable host can still fail the start |
| `subagents` | `CatalogService.ListSubagents`, each qualified `name@daemon_instance_id` as `specialized_agents` takes them |
| `branches` | `ProjectService.ListProjectBranches` for the project's checkout on that host |

- **An unanswerable list says why.** `models`, `provider_routes`, `ssh_config_hosts` and
  `derived_hosts` that could not be answered are empty, with `models_unavailable`,
  `provider_routes_unavailable`, `ssh_config_hosts_unavailable` or `derived_hosts_unavailable`
  naming the reason: the query names no agent or harness, the caller's
  vault refused, the host could not list its SSH config, or **the host keeps no credential vaults**
  and so has no provider accounts to offer. A failure of any other source (the catalogue, the branch
  listing, the session store) fails the whole answer.
- **The provider accounts are the host's own.** The daemon serves the tool from the same accounts
  service instance its Accounts screen RPC serves, attached when the host has credential vaults, and
  each read is the caller's own vault.
- **Stack parents are not limited to the project**, exactly as in the form: a PR-stack orchestrator
  of another project is offered. The daemon's own stack-parent checks still apply at start.
- **Parity.** The two stack filters are mirrored in Rust
  (`packages/tddy-tool-engine/src/start_options.rs`) and run, with the form's own TypeScript
  functions, over one shared fixture
  (`packages/tddy-web/cypress/support/fixtures/stack-parent-candidates.json`).

### Reading a terminal

`ReadSessionTerminal` answers from the daemon's screen model of the target's `main` terminal
(`tddy_task::TerminalCapture::text_grid`), the model a reconnecting browser is repainted from, so the
agent and the screen cannot disagree.

- **Which screen.** The buffer in use: the alternate screen while an application is full-screen, the
  primary screen otherwise. Scrollback is not kept by the model.
- **Which terminal.** The one the terminal RPCs resolve for `main` — the sandbox's first, then the
  host's. A jailed terminal is readable once the jail has reported its size.
- **One moment.** Rows, cursor, size and `offset` are read under the capture's lock. Rows are trimmed
  at the end, so a blank row is an empty string.
- **Refusals** are `is_error` results: `no live terminal` (with the session id) and `terminal size is
  not known yet`, besides the target refusals every target tool shares.
- **Styles (`styles: true`).** Opt-in, since a styled answer is several times larger; without it, or
  with `styles: false`, the answer is exactly the text-only one. It adds two fields:
  - `styles`: per row that has any, `{row, runs: [{from, to, fg?, bg?, bold?, dim?, italic?,
    underline?, inverse?, strikethrough?, blink?}]}`, the runs whose pen differs from the terminal
    default. Only set attributes appear. `from` is inclusive and `to` exclusive, as character
    positions in that row's `lines` entry, so a run slices the string directly; a run may reach past
    the trimmed text into the blank cells a bar paints. Two adjacent characters with the same pen
    are one run; different pens that touch stay separate. Colours are `black … white` and
    `bright-black … bright-white` for the 16 standard indices, `idx:N` for the rest of the 256-colour
    palette and `#rrggbb` for true colour. A wide character counts as one position, so runs after it
    stay aligned.
  - `highlighted_rows`, ascending: the rows painted as a bar. A row qualifies when it has a
    non-blank character and the runs covering the span from its first to its last non-blank
    character leave no default-styled gap, and either all are `inverse` or all share one identical
    `bg`. A coloured word inside an inverse bar still counts. Many TUIs mark the current item only
    this way, so the agent asks before it types. It is usually the selection but may be a status
    bar, which the tool description says; the name says what is measured, not what it means.
- **Crop box (`region`).** `{row, col, rows, cols}`: the top-left cell, zero-based, and a size, in
  screen cells (the units of `cursor`, `cols` and `rows`), to read one pane, menu or dialog.
  `lines`, `styles` and `cursor` then describe the box: rows cut to the box's columns and trimmed at
  the end, runs clipped and re-based so row 0 and column 0 are the box's top-left, `highlighted_rows`
  recomputed on the cropped rows (a menu bar inside a pane counts though the whole row holds other
  text), and `cursor` relative to the box, signed (negative above or left of it) with `inside`. The
  answer echoes the `region` read, clipped to the screen; `cols`, `rows` and `offset` stay the whole
  screen's. A wide character cut by an edge becomes a space. A box with no rows or columns, or
  wholly off the screen, is refused naming `<cols> columns by <rows> rows`. The crop runs after the
  read, on the host that owns the terminal, so a cross-host read crops there.

### Typing into a terminal

`ClaimSessionTerminal` and `SendSessionKeys` act through the same single-screen control lease the
browsers share ([Terminal sessions § Terminal Control Ownership](terminal-sessions.md#terminal-control-ownership-single-screen-mutex)).
The rule is "type only while you hold it".

- **Whose lease.** The home agent holds it as the screen `project-home:<home session id>`. The token
  is kept on the host that owns the terminal, keyed by the calling home session, the daemon that owns
  that session, and the target, so two homes never share one — on one host or across two.
- **Every send is checked.** The holder must be this home's screen, this home must have a remembered
  token, and that token must verify against the lease. The check is made explicitly, so a jailed
  terminal — whose own input path does not consult the lease — follows the same rule. A refusal names
  the holder (or says nothing holds control) and says to claim again; nothing is typed.
- **Text, then keys.** `text` is typed first: as one bracketed paste carried verbatim when the
  terminal has enabled mode 2004, otherwise raw, each line break typed as Enter (`\r`). Text holding
  the paste-end sequence `ESC[201~` is refused while pasting, since it would end the paste early.
  Typing text reads the terminal's paste mode first, so a terminal that has not reported its size
  refuses `text` (keys alone still go). `Enter` is never implied.
- **Keys wait for the echo.** With both, the text and the keys are two writes: the keys are written
  once the application has echoed the text — the terminal's output has moved past where it stood
  before the text, then held still for 30 ms (or 500 ms have passed since the echo began, for a
  screen that never holds still). An application may read bytes that arrive with the end of a paste
  as part of it — Cursor Agent holds them until its next input, so a paste and Enter in one read
  leave the text unsubmitted — and a transport in between (tmux, `coder ssh`) merges writes made
  back to back, so only the echo shows the text was read. **No echo within 5 s: the keys are pressed
  anyway** (an operator decision), a warning is logged and the answer carries `echo_seen: false`;
  otherwise `echo_seen: true`. Text alone or keys alone is one write, nothing is waited on and the
  answer carries no `echo_seen`. A failure after the text was written says the text was typed and
  the keys were not.
- **Key names**, case-sensitive: `Enter` `\r`, `Escape`, `Tab`, `BTab` `ESC[Z`, `Backspace` `0x7f`,
  `Delete` `ESC[3~`, `Up`/`Down`/`Right`/`Left` `ESC[A..D`, `Home` `ESC[H`, `End` `ESC[F`,
  `PageUp`/`PageDown` `ESC[5~`/`ESC[6~`, `Space`, `C-a` … `C-z` (`0x01` … `0x1a`), `F1`–`F4`
  `ESC O P..S`, `F5`–`F12` `ESC[15~` … `ESC[24~`. An unknown name refuses the whole request before
  any byte is written; so does a request with neither text nor keys.
- **Input offset.** Input is written with offset 0, which the terminal treats as unset and does not
  acknowledge, so a browser's un-acknowledged-input overlay is untouched.
- **Release.** `ReleaseSessionTerminal` gives the lease back when this home's remembered token is
  still the session's lease: the session is left uncontrolled, the change is broadcast with no
  holder, and a browser claims without stealing. The token is forgotten either way; a home that
  never claimed, or whose lease another screen took since, is refused naming the holder (or that
  nothing holds it), and nothing changes. After a release `SendSessionKeys` is refused until the
  home claims again.
- **A session's end takes its claims.** When a session's agent ends (or the session is stopped), its
  lease is dropped and every home's remembered token for it is forgotten, so nothing claims the
  terminal of a session that is gone.
- Not offered: mouse input, resizing, or typing into the home session itself.

### Sending a session a turn

`SendSessionMessage` and `ResumeSession` let an orchestrator drive a session the way an agent drives
a subagent: give it a follow-up turn, resume it when it has stopped, and learn when the turn ends.

- **Declared by the agent.** How a turn reaches a running agent is the agent spec's
  `coding_agent.turn_input` ([Coding agent specs § Turn input](../../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md#turn-input-coding_agentturn_input)):
  `terminal_paste` with a `submit_key` (claude-cli, cursor-cli and muse-cli declare `Enter`), or
  `acp_prompt`. The daemon
  reads the slot, never the agent's id. A session whose agent declares none is refused naming the
  agent and `turn_input`.
- **No lease.** A message is one turn, not control of the terminal: the daemon writes the text —
  as a bracketed paste when the terminal enabled mode 2004 — with offset 0, and no lease change is
  broadcast. A browser holding control keeps it. A person typing at the same moment may interleave
  with the message.
- **Text, then the submit key once the agent echoed it.** The submit key is a write of its own,
  made as `SendSessionKeys` makes its keys ([Typing into a terminal](#typing-into-a-terminal)): once
  the agent has echoed the paste, or after 5 s with no echo, when it is pressed anyway (an operator
  decision). The answer's `echo_seen` says which — `false` is a turn that may still sit unsubmitted
  in an agent that draws nothing as it is typed into, so read its terminal.
- **Refusals**, each before anything is typed: a stopped session (resume it with `ResumeSession`), a
  session waiting on a permission prompt (`AnswerSessionPermission`) or a question
  (`AnswerSessionQuestion`) that carries a `request_id`, an empty `text`, and a session without a live terminal or whose
  terminal has not reported its size.
- **Resume.** `ResumeSession` runs the web's Resume on the session's host. With a `message`, the
  agent's `turn_input` is checked **before** resuming, so a message the agent cannot take never
  leaves the session resumed with it dropped; the message is pasted once the resumed main terminal
  shows something, within 60 s, or the call answers that it was resumed but the message was not
  delivered. An empty message is no message. The agent is relaunched on the session record's
  `model`, which follows the model the running agent last reported (its spec's
  `coding_agent.model_report`), so a model its operator picked inside the agent (`/model`) survives
  the resume.
- **`acp_prompt` is not delivered yet.** No shipped agent declares it, and a session whose agent did
  would be refused saying this host cannot deliver it.
- <a id="which-route"></a>**Which route.** `ListProjectSessions` says per session how the orchestrator
  best reaches it, as `delivery_route`, decided from the session's agent spec and where it runs,
  never from the agent's name:
  - `{"kind": "terminal"}` — the session runs on a target (Coder, SSH): `SendSessionMessage`, typed
    into its TUI, which reaches the remote agent where no `tddy-tools` runs. Preferred for a target
    even when the other routes would work.
  - `{"kind": "native", "peer_name"}` — on this host, the session's agent and the orchestrator's both
    have native peer messaging (`coding_agent.peer_name`, claude-cli): message it by `peer_name`,
    agent to agent.
  - `{"kind": "inbox"}` — any other session, including one with no coding agent:
    `PostSessionMessage`, read from its inbox, which wakes it.
  A host from before routes lists `null`.
- **Learning that the turn ended.** The turn's end is the session's `attention_required` record in
  the project notification log; `WaitProjectNotifications { started_by_me: true }` waits for the
  caller's own sessions only. Read the result with `ReadSessionActivity`, `ReadSessionTranscript` or
  `ReadSessionTerminal`.

### Messages between sessions

`PostSessionMessage` lets a session answer its orchestrator, and an orchestrator leave a session
something for later, without typing into anyone's terminal — the counterpart
[SendSessionMessage](#sending-a-session-a-turn) lacks for agents that declare no `turn_input`,
and the only way a started session's agent can answer the orchestrator that
started it. The message is recorded once, as a **`message` record of the project notification log**
([Session notifications § The project notification log](session-notifications.md#the-project-notification-log)),
and read from there — nothing of the message is kept anywhere else.

- **Who may address whom** is the daemon's rule, read from the sessions' own records: one project,
  one operating-system user, on this host or another connected host, never the caller itself, and one of the caller's
  reaches — an **orchestrator** may address any session of its project it can see; a session, its
  orchestrator (the one its changeset names) and the project's main session; a **reply**
  (`reply_to`) may go to the sender of a message the caller received. Anything else is refused
  saying who the caller may address.
- **The text** is non-empty and at most 8 KiB. The answer is `{message_id, to_session_id,
  sent_at_unix_ms}`; `tddy-tools send --to <session-id> [--reply-to <message-id>] [--host <daemon
  instance id>] [<text> | -]` calls the tool and prints it, exiting non-zero with the reason when
  refused.
- **Across hosts.** The recipient may run on another connected daemon. Its host is found, in order:
  the caller's own orchestrator on the host its changeset names (`orchestrator_daemon_instance_id`);
  the sender of the message replied to, on the host that message came from; this host, when it holds
  the recipient; otherwise the host `daemon_instance_id` names, or every connected host, asked
  `ListSessions` with the caller's token — believing only a row a host reports for itself, waiting
  at most 5 s. The addressing rule is the same wherever the recipient runs. The message is recorded
  in the **sender's** log and relayed to the recipient's host
  ([Watching sessions on other hosts](#watching-sessions-on-other-hosts)), so a message to the
  caller's orchestrator, or a reply, is queued while the link is down and delivered once it is back.
  A host the room does not list, or a named host that cannot be asked, is refused naming it — a
  message is never queued for a host nobody can confirm. `ReadSessionMessages` names the sender's
  host in `from_daemon_instance_id`; the monitor's `message` lines do too.
- **Not for a person.** A message is an activity record, not an attention notification: the drawer,
  Telegram and Tddy Desktop's native notifications skip the source, and
  `ReadProjectNotifications` / `WaitProjectNotifications` never return one. It shares the log's
  1 000-record window with attention records, and an evicted, undelivered message is counted in
  `lost`.
- **Reading.** `ReadSessionMessages { after_message_id?, limit? }` answers the messages addressed
  to the caller that it has not read yet, oldest first, at most 50, through its **inbox position** —
  a `seq` into the log kept beside its watches in `session-watches.json`, advanced past what is
  answered. It holds no message: it is a reference into the log.
- **The inbox watch.** `CreateSessionWatch` with the kind `message` alone and no session selected
  creates the caller's **inbox watch**: the messages addressed to it, whoever sent them. It is the
  one watch a session that is not an orchestrator may hold (see
  [Watching sessions](#watching-sessions)), and it is delivered like any watch — on the holder's
  next tool answer, pasted by the idle wake when it holds one, or streamed by
  `tddy-tools monitor --kinds message`, which prints each message as a `message` line carrying its
  text whole (JSON escapes the newlines, so it stays one stdout line).
- **Delivered once.** A message addressed to a session is handed to it once across its watches and
  its reads, under the project's lock: a watch skips a message the inbox position has passed, and a
  read skips one a watch of the reader has already delivered.

#### Reporting to the orchestrator

A session started by an orchestrator on this daemon is told, at launch, who its orchestrator is and
to report its progress and status to it periodically — when it starts, after each milestone, when it
is blocked and when it finishes — over **exactly one channel**, chosen by where it runs and what both
agents can do:

| The child | Its channel |
|---|---|
| On the orchestrator's host, both agents declaring native peer messaging (`coding_agent.peer_name`: Claude Code) | Claude Code's own peer messaging, addressed to the orchestrator's **peer name** |
| Any other child on the orchestrator's host | `tddy-tools send --to <orchestrator session id> "<report>"` |
| On a Coder or SSH target (no tddy software there) | `tddy-tools send --to <orchestrator session id> "<report>"`, where the `tddy-tools` on `PATH` is the bash shim the launch installed beside the agent in the worktree's `.tddy/bin/`: `send` appends the `TddyMessage` line to the worktree's `.tddy/hooks.log` itself, so the target's login shell (zsh on Coder workspaces and macOS) cannot change how the report is read |

- **Peer names.** A session of an agent declaring `peer_name` is launched under
  `tddy-<session id>` (`claude --name …`) when it is an orchestrator (`is_orchestrator_role`) or a
  child reporting to one, on this host — on start and on resume. The name is a function of the
  session id, so nothing more is recorded.
- **Where the guidance goes.** An agent with the operator-notify system prompt (Claude Code) carries
  it there, after the notify guidance, and a resume writes it again from the changeset's
  orchestrator link. Any other agent — Codex, Muse, Cursor, OpenCode, a session holding a role — gets
  it ahead of its first prompt, under `## Your task`; a start with no prompt starts on the guidance
  alone. A target child whose agent installs no hooks is still given a hook token, so its log is
  followed.
- **A target child's report.** The child sends with the shim's `tddy-tools send`, which appends the
  `TddyMessage` line — carrying the `message_id` the send printed — to the worktree's hook log; the
  daemon's follower turns it into the `message` record `PostSessionMessage` publishes, from the child
  to the orchestrator its changeset names, so it reaches the orchestrator's inbox watch and reads like
  any message, under the very id the child printed. A line with no `text`, a child
  with no orchestrator, an orchestrator on another daemon, and a text `PostSessionMessage` would
  refuse are dropped, each with a log line.
- **A target child's inbox.** A message posted for a followed target session is appended to the
  worktree's `.tddy/messages.jsonl` (one JSON object per line) through the shell its hook log is
  followed through, and the shim's `tddy-tools monitor` prints the new lines in order — the target
  has no daemon socket, so the file is the inbox.
- **Not covered.** A child whose orchestrator runs on another daemon, a sandboxed child and an ACP
  child are given no back-channel guidance
  ([todo](../../dev/todo/2026-11-21-back-channel-for-sandboxed-and-acp-children.md)).

### Answering a permission prompt

A claude-cli session started by an orchestrator (its changeset's `orchestrator_session_id`) holds
its `PermissionRequest` hook open for that orchestrator's decision, for at most
the answer wait (120 s; declared as `coding_agent.answer_wait_secs` in the agent's spec) ([Claude Code CLI session § Waiting for an orchestrator's answer](claude-cli-session.md#waiting-for-an-orchestrators-answer)).
`AnswerSessionPermission` gives that decision.

- **The request** is offered in the same shape as an ACP subagent's (`PermissionRequestView`): the
  tool as `title`, its ACP `kind` (`execute` for `Bash`; `edit` for `Edit`, `MultiEdit`, `Write`,
  `NotebookEdit`; `read` for `Read`, `Glob`, `Grep`; `other` otherwise), its parsed input, and the
  options `allow_once` ("Allow once"), `allow_always` ("Allow always", only when Claude sent
  permission suggestions) and `reject_once` ("Reject").
- **Checks, in order**, each refused as an `is_error` result naming why, and each leaving the hook
  waiting:
  1. the caller is the target's orchestrator — the session `orchestrator_session_id` names, on the
     host `orchestrator_daemon_instance_id` names (the target's own host when absent): `permission
     denied: session <caller> is not the orchestrator of session <target> (its orchestrator is …)`;
  2. nobody answered it already: `permission request '<id>' was already answered by orchestrator
     session <id>` (the daemon remembers its last 1024 answers);
  3. the target's pending question is open under that `request_id`, and a hook is still waiting on
     it: `no permission request '<id>' is pending on that session` — also after the wait timed out;
  4. it is a permission, not a question: `… is a <kind> question, not a permission: answer it with
     AnswerSessionQuestion`;
  5. the option is one the request offers: `permission request '<id>' offers no option '<option>'`.
- **Then** the hook is woken with the answer, a `completed` row under `permission:<request_id>` is
  appended to the target's activity (the request, and who answered what), and its pending question
  is cleared. Once the hook is woken the answer stands: failing to write the row or clear the
  question is logged, and the child's next status report clears the question.
- **Across hosts.** The hook waits for an orchestrator whose main terminal the daemon it runs on
  serves. For an orchestrator on another host, the child's host asks that peer once, within 3 s;
  a peer that says no or cannot answer in time gets no wait, and Claude's own prompt appears. The
  wait stays on the child's host and the answer is forwarded there
  ([claude-cli session § Waiting for an orchestrator's answer](claude-cli-session.md#waiting-for-an-orchestrators-answer)).
- **A conversation spawner** reads its child's `request_id` with `ReadSessionActivity`, scoped to the
  sessions it started (see [Conversation spawners](#conversation-spawners)).
- **The pending question is cleared only if it is still the answered one**, for a permission as for
  a question: the hook has returned, so Claude may already have recorded its next.

### Answering a question

An orchestrated claude-cli session's `AskUserQuestion` waits the same bounded way a permission does
(`PreToolUse` hook, [Claude Code CLI session § Waiting for an orchestrator's answer](claude-cli-session.md#waiting-for-an-orchestrators-answer)),
and `AnswerSessionQuestion` gives the answers. With no orchestrator on the host, or no answer in
time, the child shows its own dialog.

- **Checks, in order**, each refused as an `is_error` result naming why, and each leaving the hook
  waiting: the caller is the target's orchestrator; nobody answered it already; the target's pending
  question carries a `request_id` (a `tool` session's clarification does not: it is answered through
  that session's own presenter) and is the one asked for; it is a question, not a permission (`…
  answer it with AnswerSessionPermission`); a hook is still waiting on it; and the answers fit the
  question the waiter recorded.
- **What fits.** `other` is free text and always accepted. Refused, naming the question: an index
  the call has no question at; a question answered twice; a label the question does not offer, as
  spelled; more than one answer to a single-choice question (a label and `other` count one each);
  an answer that selects nothing. A question the answers leave out is not refused: Claude shows it.
- **Then** the hook is woken with the answers, a `completed` row under `question:<request_id>` is
  appended to the target's activity (`{"answeredBy", "answers": [{"questionIndex", "selected",
  "other"?}]}`), and the target's pending question is cleared if it is still that question. As for a
  permission, once the hook is woken the answer stands: a failed write is logged, not refused.
- **Same host only**, and a spawner reads and answers its children, as for a permission.

### Waiting for notifications

`WaitProjectNotifications` and `ReadProjectNotifications` tell the project-home agent what happened in
its project without polling: a session finished, waits for input, asks a question or a permission, or
an agent wrote it a notification.

- **The log.** Every `ATTENTION_REQUIRED` notification of a project's sessions
  ([Session notifications](session-notifications.md#the-project-notification-log)) is appended to
  that project's log on the daemon that published it. A record carries `seq`, `session_id`, `label`,
  `kind`, `source`, `text`, the agent's own notification (`agent`) and the question with its
  `request_id` (`question`), so `AnswerSessionPermission` can act on it, `at_unix_ms`, and the
  session's orchestrator (`orchestrator_session_id`, left out for a session no orchestrator started).
- **The cursor** is the decimal `seq` of the last record returned. Passing `next_cursor` back returns
  only what came after it, and it survives a daemon restart. The `next_cursor` of an empty page is
  the log's newest `seq` (`"0"` for a log that never held one), so polling from it neither repeats
  nor skips a record. A cursor that is not a decimal `seq` is refused naming it.
- **The window** is the newest 1000 records per project. A cursor older than it answers
  `lost: N`, the records evicted before they were read; it is never silently trimmed.
- **A wait** is capped at 20 s, the remote-call clamp, also on a call relayed to another host. A
  timeout answers `timed_out: true` and the cursor to wait from again. A home agent waiting in the
  tool is inside a tool call, so it reports `Running` and counts as active.
- **Scope.** Records are those of the caller's operating-system user, never the home session's own.
  `started_by_me: true` narrows them to the sessions whose orchestrator is the caller — what an
  orchestrator waits on to learn that a session it drives finished its turn. A non-boolean is refused.
  One host per call: `daemon_instance_id` forwards it to that host's log, and there is no merged view
  across hosts.
- **Tool guidance.** The descriptions tell the agent to wait with the last cursor, that a timeout means
  nothing happened, and never to wait in a loop with nothing to decide.

### Watching sessions

A watch is a filter over the project notification log with its own position in it. An
orchestrator collects what its watches matched by waiting with `WaitSessionWatchEvents` (or a
`tddy-tools monitor` under `Monitor`), or on whatever tool call it makes next. A watch never
interrupts it unless it opts into the idle wake.

- **Creation.** `CreateSessionWatch` names sessions by `session_ids`, or every session the caller
  started with `started_by_me`, or both — at least one of the two, except the **inbox watch**,
  which selects no session and is the caller's own (below). `kinds` names which of the fifteen kinds
  match (all of them when none is named): a `question` or `permission` prompt, a `turn_finished`
  (`Done`), a `waiting_for_input` (`WaitingForInput` with no question — an activity-status record
  carrying a question matches nothing, since its `pending_question` record already announced that
  prompt), an `agent_notification`, an `ended` (`session_ended`), a `message`, a `trunk_commit`
  (the caller's own, see [Watching the trunk](#watching-the-trunk)), a `work_queue` — a work item of
  the caller's own queue moved (reordered or given other parents) by anyone but the caller's own agent, a
  `became_idle` or `became_active` ([below](#session-idle-and-active-events)) — or an
  `activity` event: one per tool call of the watched session, published when the call ends
  (`completed` or `error`), carrying the call's id, tool name, status, input and output — either cut
  at 4 KiB on a character boundary, `truncated` saying so — and the paths an edit declared. An
  activity event is recorded in the log only while some watch — here, or a follow on another host —
  asks for the kind on that session, and never wakes: only a wait returns it. `activity` (on the
  watch, and again on one wait, intersected with the watch's) narrows the events by `tool_names`,
  `statuses` (`completed`, `error`), `text` (a regular expression matched, per line, over the input
  and the output — `^REPORT:` catches a child that reports on stdout) and `paths` (path prefixes of
  what the call changed). A `host` event is one line about a host on the watched session's hosts
  roster: its scheduled shutdown set (or moved earlier), extended or cancelled, the host added to
  the roster by hand, started, stopped, unreachable or reachable again, or one of its start/stop
  tasks ending — the roster owner's own activity, so the owner's self-watch hears it and an idle
  wake reaches it. `ttl_seconds` is
  required, from 1 to 86400 (24 hours); `RenewSessionWatch` restarts it for one of the caller's
  watches. `wake_when_idle` (default `false`) opts the watch into the idle wake (below);
  `RenewSessionWatch` turns it on or off, and keeps it when the call names none. Every watch answer
  carries it. One orchestrator holds at most 16 live watches.
- **Visibility.** A watch sees exactly what the inbox tools see: the caller's project and operating-system
  user, never the caller's own session — on this host and on every connected host
  ([Watching sessions on other hosts](#watching-sessions-on-other-hosts)). A `session_ids` entry
  that no connected host lists in the project (waiting at most 5 s for them), or one of another
  project here, is refused naming the session; naming the caller's own session is
  refused saying why — except a watch of the kind `trunk_commit` alone, which is how an orchestrator
  watches its own trunk activity, or of the kind `work_queue` alone, which is how it watches its own
  queue's moves. A caller that is not an orchestrator is refused by the role guard — except its
  **inbox watch**, the one watch any session may hold: `CreateSessionWatch` with the kind `message`
  alone and no session selected, matching the messages addressed to it
  ([Messages between sessions](#messages-between-sessions)); every other watch tool call from such a
  session is still denied. An
  orchestrator whose agent declares no `turn_input` — or one whose `turn_input` is `acp_prompt` — is
  refused a watch with `wake_when_idle`, naming the agent, in the words `SendSessionMessage` uses: it
  promises a wake that such an agent cannot take. A watch without the wake is created for it. An
  inbox watch asking for the wake is refused the same way when its holder's agent takes no turn.
- **Delivery.** Every tool answer the orchestrator receives on this host whose result is a JSON
  object gains a `watchEvents` key when something is waiting:
  `{events, lost, ended}` — the records its watches matched since the last answer, oldest first, at
  most 50 (the rest ride on the next answer), each delivered once across all its watches and across
  concurrent calls; `lost` counts matched records the log evicted before delivery; `ended` names the
  watches that ended since the last answer, with why (`expired`, `orchestrator_ended`,
  `sessions_ended`). An error answer carries nothing and consumes nothing, a non-object result
  carries nothing, and the streamed `ExecuteTool` path carries nothing. A watch has its own position:
  reading the inbox does not consume watch events, nor the reverse.
- **Lifetime.** A watch ends at its expiry, when cancelled, when its orchestrator's own agent ends,
  or when every session in `session_ids` has ended and `started_by_me` is off; an ended watch is
  reported once in the next delivery's `ended` and is gone from `ListSessionWatches`. Watches are
  kept per project at `<data dir>/projects/<project_id>/session-watches.json`, whole-file atomically
  rewritten on every change, so a watch and its position survive a daemon restart and the
  orchestrator's `/clear`.
- **Waiting for events.** `WaitSessionWatchEvents` streams the caller's watches: it waits in a
  **window** and returns at the first of — `max_events` events held (default 1, so the first event
  returns at once; at most 50, which is also the most one answer carries); `settle_ms` after its
  first event (default 0, no settle; at most 5000), to take a burst in one answer; a `lost` count or
  an ended watch to report; or `timeout_ms` elapsing (default 60000, a minute; at most 1800000, 30
  minutes — as long as `Monitor` runs one command). Claude Code moves a tool call held past about
  two minutes to the background as a task whose answer arrives when it returns, so a long hold does
  not block the agent. Over LiveKit the call is still clamped to the remote block ceiling (20 s).
  `kinds` and `session_ids` narrow one call to a subset of what its watches cover; what it does not
  pick stays pending — neither returned nor acknowledged — for a later call, another stream, or a
  tool answer once the stream's lease lapses. The first call starts a stream and is answered its
  `stream_id`; each later call presents it with `ack_seq`, the `next_ack_seq` of the answer it acted
  on, which acknowledges exactly what that answer handed. A watch's position advances only past
  what was acknowledged, stopping before the first record it still owes, and an acknowledged record
  is never handed again, across restarts. While a stream keeps calling, it holds its watches under
  a lease (15 s past its last call): their events ride on no tool answer and wake nobody. When the
  lease lapses, what was never acknowledged returns to both — handed once, by whichever of the
  wake or a tool answer acts first, and the other finds nothing. A new stream on the owner's own watch
  takes it over at once, resuming from the last acknowledged position; the superseded stream's wait
  ends `replaced` and its held call answers `stopped` with that cause. A watch nobody resumes ends
  at its TTL.
- **Streaming to a monitor.** `tddy-tools monitor` streams a watch to a process — one JSON object
  per stdout line, for Claude Code's `Monitor` tool to turn into notifications. Without `--watch`
  it creates a watch through `CreateSessionWatch` and prints a `watch` line; with `--watch <id>`
  (repeatable) it attaches to existing watches; with `--kinds message` and no `--session` or
  `--started-by-me` it creates the caller's inbox watch, which any session may stream. It then
  loops `WaitSessionWatchEvents` with a one-minute window, taking up to 50 events a call: each event
  is printed as an `event` line — a matched message as a `message` line carrying its text whole
  ([Messages between sessions](#messages-between-sessions)) — (compact, or with the full log record
  under `--full`), `lost` and `ended` are printed as they come, and the next call acknowledges the
  batch. A window that passes with nothing to hand answers `stopped` with cause `timed_out`, which
  the monitor re-arms silently — that is the stream's heartbeat. A wait ended another way — the
  operator cancelled it, the agent stopped it, a newer wait took its watches over — is printed as a
  `stopped` line and the monitor exits 0. It exits 0 once every streamed watch has ended, and
  non-zero after an `error` line on any refusal, transport error or per-call deadline lapse
  (`timeout_ms` + 10 s).
- **Pending waits.** Every held `WaitSessionWatchEvents` stream is a **wait** the daemon records,
  in memory, beside the stream leases: its id is the stream's, it covers the watches its calls name
  narrowed by their pick, it starts at its first call and lives while the calls keep coming (each
  call's window is its deadline; a window that passes ends it `timed_out` for the next call to
  re-arm). The agent lists its own waits with `ListSessionWaits` and stops one with
  `StopSessionWait`; the operator sees the project's waits in the Work queue pane's indicator and
  cancels one from the web — the held call returns at once, answered `stopped` with cause
  `cancelled_by_user` and the operator's OS user. A wait is never silently taken over: a newer wait
  of the same owner that names one of its watches ends it `replaced`, and both calls' answers say
  so (`replaced` names what each new wait took).
- **Waking an idle orchestrator (opt-in).** Only a watch created or renewed with `wake_when_idle`
  wakes: an orchestrator holding one that is idle is sent one turn carrying what its waking watches
  matched, instead of waiting for its next tool call. The wake is off by default because an injected
  turn lands in the operator's conversation and can cut across what they are typing; wait with
  `WaitSessionWatchEvents` instead, and opt in only when the orchestrator must be woken and will not
  be waiting. Idle means its main terminal is live,
  it waits on no question of its own (an idle prompt records none), and its reported status is `Done`, `WaitingForInput`,
  `Started` or `Ended` (no status counts as `Started`); `Running` and `ExecutingTool` are mid-turn
  and are not woken. The turn is one pasted `[tddy watch]` message listing each event of its waking
  watches with its session, kind and `request_id`, plus anything lost and the waking watches that
  ended. It is pasted and submitted as `SendSessionMessage` pastes a turn: the submit key once the
  orchestrator has echoed the paste, or after 5 s with no echo. A burst is
  coalesced by a 2-second settle, and two wakes of one orchestrator are at least 30 seconds apart.
  Each orchestrator is woken by one wake at a time, and one orchestrator's wake never waits on
  another's: a wake coming due while that orchestrator's last one is still pasting fires when it
  ends, still keeping the gap. While a wake pastes, the project's other watch calls — create, list,
  renew, cancel, collection on a tool answer, stream calls — go on; only the woken orchestrator's
  own collections and stream calls wait for the paste to end, so nothing being pasted to it is
  handed to it a second time; a watch cancelled while the wake pastes stays cancelled.
  The events in a wake count as delivered, so they do not ride on a later tool answer; a paste
  that fails delivers nothing, and what was waiting waits for the next chance. A busy orchestrator
  is woken once its turn ends with events still waiting. A stopped orchestrator is never started
  by a wake. A watch kept before `wake_when_idle` existed does not wake.

#### Watching the trunk

The daemon watches each project's remote trunk (its main branch ref, e.g. `origin/main`) for its
orchestrators, so a running orchestrator learns within about a minute that the trunk moved and can
refresh its home before it starts more work.

- **Who is subscribed.** Every orchestrator-role session (`project-home` main and `orchestrator`) is
  subscribed when it starts and when it resumes. No other session ever is.
- **One poller per project.** However many orchestrators of a project run, the daemon polls its
  trunk once per interval, and stops polling as soon as no subscribed session is live: a stopped,
  ended or deleted session is dropped within seconds, the project's poller with its last subscriber.
- **The read.** The trunk is read through the daemon's **GitHub inbox**, one cached row per
  repository and branch, so projects sharing a repository share its reads. The trunk's newest 100
  commits are read **conditionally**, with the ETag of the last answer, so an unchanged trunk costs a
  free `304`; the row is re-read at most every 30 s. The next poll waits out GitHub's
  `X-Poll-Interval` (60 s when it names none), and at least 60 s after a failed read. Every 15
  minutes the read ignores its ETag. The first answer is a baseline: nothing already on the trunk is
  reported.
- **Identity.** A **Local gh** project is read through the host's `gh api -i`, as the session's OS
  user ([Local gh](#local-gh)); `gh` exits non-zero on a `304`, which is read as "not modified".
  Any other project is read through the REST API with the project's GitHub account, from the vault
  of the GitHub user who started or resumed the first subscribed orchestrator; the token is read
  again on every poll, so one rotated in the vault is used from the next poll on. A repository
  watched by several projects is read with the identity of the project that subscribed to it last.
- **What an orchestrator receives.** Each new commit becomes one `trunk_commit` activity on every
  subscribed orchestrator — a record of **its own session** in the project notification log, one
  line `origin/main: <short sha> <subject> (<author>)`, oldest first. A tip that does not descend
  from the one last seen is reported once as `origin/main was rewritten: <old> -> <new> <subject>
  (<author>)`.
- **Reading it.** An orchestrator reads its trunk activity through a watch of its own session with
  the kind `trunk_commit` alone: on its next tool answer, through `WaitSessionWatchEvents` /
  `tddy-tools monitor`, or — when the watch opts in with `wake_when_idle` — as a wake when it is
  idle. The records are its own, so
  `ReadProjectNotifications` / `WaitProjectNotifications` never list them — to itself or to another
  orchestrator — and no operator surface shows them
  ([Session notifications](session-notifications.md)).
- **Not refreshed for it.** The watch reports; refreshing the home worktree stays the
  orchestrator's decision.
- **Known limitations.** Only `github.com` remotes are watched; a project on GitHub Enterprise or
  elsewhere is logged and left unwatched. A burst of more than 100 commits between two polls is
  reported as a rewrite, since the last tip seen is outside the window read.

### Session idle and active events

The daemon turns a session's reported status into two events an orchestrator can watch for, and that
the automations engine runs on. A session is **active** while its hook-reported status is `Running` or
`ExecutingTool`; any other status (`Started`, `WaitingForInput`, `Done`), or none, is **idle**.
`Ended` is neither — the agent is gone, and the `ended` kind already says so.

On every `ReportSessionStatus` the daemon compares the status it held with the reported one:

| previous \\ reported | `Started` | `Running` / `ExecutingTool` | `WaitingForInput` / `Done` | `Ended` |
|---|---|---|---|---|
| none / `Ended` | `became_idle` | `became_active` | `became_idle` | — |
| idle (`Started`, `WaitingForInput`, `Done`) | — | `became_active` | — | — |
| active (`Running`, `ExecutingTool`) | `became_idle` | — | `became_idle` | — |

- A session that comes up — `Started` with no previous status, or after `Ended` — is idle and
  emits `became_idle`. A report that stays on its side of the line (`Running` → `ExecutingTool`,
  `Done` → `WaitingForInput`) emits nothing.
- Each transition is published after the status's own notification, so a `Done` report yields its
  `turn_finished` record and then a `became_idle` one; it carries the reported `activity_status`.
- Both are watch kinds (`became_idle`, `became_active`) and follow every watch rule here — visibility,
  ownership, delivery, wake opt-in. They are recorded in the project notification log like any other
  record, and `tddy-tools monitor --kinds` accepts them.
- They are machine signal, not attention: the drawer, Telegram, Tddy Desktop and
  `ReadProjectNotifications` skip them ([Session notifications](session-notifications.md)).
- **Nothing stops a session for idleness.** A project's main stays up until the operator stops it, and
  resumes as always on `EnsureProjectHomeSession`. Stopping an idle session is an automation an
  orchestrator creates, never a default. A `daemon.yaml` that still carries
  `project_home.idle_stop_secs` loads, the value is ignored, and the daemon logs one warning at
  startup naming the key ([Daemon settings](daemon-settings.md#retired-keys)).

### Watching sessions on other hosts

An orchestrator watches, and is messaged by, the sessions it started on another connected daemon
exactly as it does its own host's. Each host's project notification log stays the source of truth
for its own sessions; the records that concern a session held elsewhere are **relayed** there and
appended to that host's own log, so its watches, inboxes, idle wake, `WaitSessionWatchEvents` and
`tddy-tools monitor` read them unchanged.

- **What is relayed, and where.** Every record of a session whose orchestrator runs on another host
  (its changeset names `orchestrator_daemon_instance_id`) goes to that host; a message goes to its
  recipient's host; every record of a session another host's watch names in `session_ids` goes to
  that host until the watch expires (`CreateSessionWatch` registers the follow, `RenewSessionWatch`
  registers it again and names a session it could not). The follow carries whether the watch asks
  for the `activity` kind — the watched host records and relays a session's tool calls' ends only
  while something asks, so a remote `activity` watch makes its host record the session it watches.
  A record is routed when it is appended.
  Only a host's own records are relayed — a relayed record never travels a second hop.
- **Every event names its host.** Watch events, streamed events, monitor lines and
  `ReadProjectNotifications` records carry `daemon_instance_id`: this host's id for its own
  sessions, the origin's for a relayed record.
- **Delivery.** The outbox is the sender's log. Per (project, destination host) the sender keeps a
  cursor, persisted in `<data dir>/notification-relay.json` and advanced only when the destination
  acknowledges a batch (at most 100 records, one operating-system user). A destination that does
  not take its batch — unreachable, or not answering within 10 s — is retried every 5 s; nothing is
  lost while its records stay in the sender's 1 000-record window. The receiver keeps, per origin
  host, the highest origin `seq` it holds (recovered from its records on restart), so a batch sent
  again after a lost acknowledgement appends nothing twice. Both ends persist, so either restarting
  resumes where it stopped.
- **Lost, never dropped silently.** A record routed to a host and evicted from the sender's window
  before that host took it is counted in the next batch's `lost`; the receiver appends a **relay
  gap** — a record no reader lists and no watch delivers as an event — and every watch reports its
  count once in `lost`, including after the receiver's own window has evicted the gap. A
  **destination host** is reported the same way, by its own side of the relay: one off the roster of
  live hosts for more than 30 s, and one that answers the relay call with an unknown internal tool
  name (a daemon built before the relay existed — reported once per episode, with what it answered),
  is recorded as a record no reader lists and no watch delivers, counted in every watch of the
  project as `lost`, and named in the record's text for whoever reads the log. A destination that
  reappears is not reported again; a send that succeeds clears its episode.
- **Transport.** No transport of its own: a batch is an `ExecuteTool` call addressed at the
  destination under the internal name `tddy.relay.SessionNotifications` (a follow under
  `tddy.relay.FollowSession`), over the peer forward every target tool uses. These names are
  **never tools**: no listing or schema offers them, `StreamExecuteTool` refuses them, and
  `ExecuteTool` serves them only when the call arrived over the common room, addressed at this host,
  naming no session, carrying a **relay token** — one a fleet daemon minted with its own signing key
  under the `relay` principal, for the GitHub user the batch names — and a body that is a relay
  request. An agent holds only user and agent tokens, so its call is refused however it arrives.
- **What a receiver accepts.** A relayed record is appended only when it is relayed for a session
  the receiver holds in the batch's project, and that session is the orchestrator that started the
  record's session, the recipient of its message, or the owner of a live watch naming its session.
- **Answering and steering** a remote child need nothing of this: `AnswerSessionQuestion`,
  `AnswerSessionPermission` and `SendSessionMessage` already reach its host as target tools.

### Following a session

`ReadSessionActivity` and `ReadSessionTranscript` let an orchestrator follow a session of its project
the way a person follows it in the web UI, on any eligible host.

- **One paging contract, and no unpaged call.** Both take `cursor` (empty for the start) and `limit`
  (default 50, at most 200; a larger value is clamped, and `clamped_to` says so) and answer `items`,
  `next_cursor` and `has_more`. A cursor no page returned is refused as an `is_error` result naming
  `invalid cursor`.
- **Activity pages forward** by each call's `log_seq` — the line of its latest row in the
  append-only `agent-activity.jsonl` — so polling with the last `next_cursor` returns exactly what
  happened since: the calls made since, and the calls that finished since (a call read while
  `running` comes back `completed`). On an empty page `next_cursor` is the cursor passed. It is not
  `activity_seq`, the session room's tick, which several calls share and which a row written by a
  hook never carries. A call keeps its start time once it finishes. It reads every
  call of the session, not the 500-call tail the session view shows. `statuses` filters by call state
  and still pages by sequence: `agent-activity.jsonl` records only tool calls, so state is the kind
  there is.
- **The transcript pages newest first** by default: an empty cursor is the newest page, each page is
  oldest first, and `next_cursor` is the page's first `seq` (pass it back for the page before).
  `from_cursor` reads forward instead, and its `next_cursor` is the position after the page. An
  item's `seq` is its position in the transcript `GetAcpReplayPage` pages, and its `kind` is
  `user_message`, `agent_message`, `agent_thought`, `tool_call` (its text is the call's title),
  `plan` or `other`. A claude-cli session's transcript holds tool calls only: its user and
  assistant text is not kept on the server
  ([TODO](../../dev/todo/2026-10-25-claude-cli-transcript-has-no-conversation-text.md)).
- **The pending question.** Every activity page carries `pending_question`, `{kind, header, question,
  options, allow_other}` or `null`. It is kept in the session directory as `pending-question.json`,
  beside the `pending_elicitation` flag, by two writers:
  - a **tool session's** own process, from its presenter's mode: a select (`kind: select`, with the
    clarification's header, options and `allow_other`), a multi-select (`multi_select`) or a
    free-text prompt (`text`). Any other mode clears it.
  - the **daemon**, for a **claude-cli session**: the session hook sends the agent's own `message`
    with the `WaitingForInput` status (`ReportSessionStatusRequest.message`), recorded as
    `kind: permission`. The next status — or a wait reported with no message — clears it.

### Terminating a session

`TerminateSession` stops a session of the caller's project, on any eligible host, exactly as the web
UI's Terminate does: the target's host sends **SIGTERM** to the main agent it holds for the session,
through the same code `SessionService.SignalSession` runs (`signal_held_session` in
`tddy-agent-launch`), on the sessions directory the host resolved the target from.

- **Nothing else changes.** The session's record, its worktree and its branch stay; a terminated
  session can be resumed like any stopped one.
- **Refusals.** A session the daemon holds no running agent for is an `is_error` result
  (`session has no running agent`) and nothing is signalled; another project's session is refused like every
  target tool's and its process is left running.
- **Not offered:** `DeleteSession` (which removes the worktree), SIGINT and SIGKILL.

### Git tools

A project-home session can run git on **another session's worktree** in its project. Targets are
resolved as for the project-home tools: same project, never the home worktree (refused
naming `project-home`), never a session holding an orchestrator role (its worktree is the home
worktree), and only an orchestrator-role caller may run them. They are in the project-home
session's offered set, so they are advertised to it and pre-approved in its `--allowedTools`.

| Tool | Arguments | Runs |
|---|---|---|
| `CommitSessionWorktree` | `session_id`, `message`, `paths?` (every change when empty) | always |
| `PushSessionBranch` | `session_id`, `force_with_lease?` | plain push always; force-with-lease only on an inactive target |
| `RebaseSessionBranch` | `session_id`, `onto` | inactive target |
| `StashSessionWorktree` | `session_id` (untracked files included) | inactive target |
| `ResetSessionWorktree` | `session_id`, `mode` (`soft`/`mixed`/`hard`), `to` | inactive target |
| `CheckoutSessionWorktree` | `session_id`, `to` | inactive target |
| `CleanSessionWorktree` | `session_id` | inactive target |

- **Activity gate.** Every operation that rewrites the target's files or history — and a
  force-with-lease push, which rewrites the remote branch its agent builds on — is refused while the
  target session is active, as an `is_error` result naming the session ("… is active; stop it
  before rewriting its worktree"). Commit runs beside an active agent; its next edit lands in a
  later commit.
- **Rebase conflicts** are a result, not an error: the rebase is aborted (`git rebase --abort`),
  the worktree is left as it was, and `result_json` carries `{"conflict_paths": [...], "aborted": true}`.
- **Identity.** Every git command runs with the `GIT_*` environment the target session itself
  starts with (its project's account, or the host's `gh`). When that does not resolve, the
  checkout's own git identity applies. A ref argument that starts with `-` is refused.
- **Push** goes to the project's remote (`ProjectData.remote_name`, default `origin`) under the
  worktree's branch name. A daemon-run push carries the project account's token through a
  per-command credential helper (`TDDY_PUSH_ACCOUNT_TOKEN` in the environment, never in argv or
  logs), so an HTTPS remote is answered with the account's credential; a Local gh project answers
  with its `gh` token.
- No merge, PR or branch-creation tools here — the `pr_*` tools cover those.

## Related

- [Cloning over SSH](clone-ssh-passphrase.md) — the passphrase question a clone asks.
- [Per-project GitHub identity](github-identity.md) — what a session does with the account its project assigns, or with the host's `gh` login for a Local gh project.
- [Git integration base ref (worktrees)](../coder/git-integration-base-ref.md) — validation, default ref, project registry fields.
- [gRPC remote control](../coder/grpc-remote-control.md) — daemon and transport roles.
- [Web terminal](../web/web-terminal.md) — Connection screen UI.
- [LiveKit peer discovery and host selection](livekit-peer-discovery.md) — **`ListEligibleDaemons`**, **`StartSession`** routing across daemons sharing **`livekit.common_room`**.
