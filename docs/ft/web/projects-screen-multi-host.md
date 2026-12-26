# Projects screen & multi-host projects

## Purpose

Give **tddy-web** a first-class, dedicated **Projects** screen (route **`/projects`**)
instead of the projects table embedded in the old sessions view
(**`ConnectionScreen`**). From this screen an operator can create a project and —
new capability — **add an existing project to a different host**, reusing the same
logical **`project_id`** so it is recognizably the same project across hosts.

A "host" is a **daemon instance** (`tddy-daemon`). The set of hosts an operator can
target is exactly the set of **connected `tddy-daemon` LiveKit participants at that
moment** — the same source that already powers **`ListEligibleDaemons`** (LiveKit
common-room participant discovery).

## Screen

**`/projects`** renders via **`ProjectsAppPage`** (data container) + **`ProjectsScreen`**
(presentational), following the existing screen shell pattern
(`VmsAppPage`/`WorktreesAppPage`) with the shared **`DaemonNavMenu`**. A
**Projects** entry is added to the nav menu.

The screen:

- Lists projects **grouped by logical `project_id`**. Because a project may now live
  on multiple hosts, each project shows one **host row** per hosting daemon
  (`daemonInstanceId`), with that host's checkout path (`mainRepoPath`).
- Provides the **create-project** form relocated from `ConnectionScreen`
  (name, git URL, optional user-relative path) → **`CreateProject`**.
- Provides a per-project **"Add to host"** control: a host selector populated from
  **`ListEligibleDaemons`**, **excluding hosts that already host that project**, plus
  a submit that calls **`AddProjectToHost`** and then refreshes the list.

The projects table and create-project form are **removed** from `ConnectionScreen`;
the session-to-project/host association helpers (`sessionProjectTable.ts`) remain,
as the sessions views still use them.

## Default branch

Each project card exposes a **default branch** selector — the project's integration base ref
(`main_branch_ref`), the branch new worktrees are cut from. See
[Git integration base ref](../coder/git-integration-base-ref.md) for the resolution contract.

- The selector is a **dropdown of the project's remote branches**, sourced from
  **`ListProjectBranches`** (`git branch -r`, most-recent first) for the project's first host row.
  **Any** remote branch is selectable, including slash-containing names (`origin/release/2025`).
- The current stored default (`ProjectEntry.main_branch_ref`) is shown **selected**. When a project
  has **no** stored default (legacy), the dropdown pre-selects **`origin/master`** when present,
  otherwise **`origin/main`** — matching the live default-resolution order — so a sensible default
  is always shown without implying one has been persisted.
- Choosing a branch calls **`SetProjectDefaultBranch`** (project id + chosen ref + the host's
  `daemon_instance_id`) and refreshes the list. Because the default branch is a **property of the
  logical project**, the daemon applies it to every host row that owns the same `project_id`
  (peer-forwarded like **Add to host**), and the selection persists across hosts.

## Accounts

Each project card has an account control **per provider**, one row for each provider the signed-in
person's credential vault has an account at (plus any provider the project is assigned at that the
vault lacks). A row is in one of three states, shown distinctly:

- **assigned** — the chosen account's label;
- **No account assigned** — the person never chose one, and operations needing one will say so
  rather than use another;
- **Unavailable on this host** — an account is assigned, but this host's vault does not hold it.

The choices come from the accounts list of the [accounts screen](accounts-screen.md). Choosing sends
**`SetProjectAccounts`** with the project's whole assignment list, to the host the request names; the
other hosts owning the same `project_id` keep their own rows (see
[the open TODO](../../dev/todo/2026-10-14-project-account-assignment-reaches-one-host.md)). A locked or
missing vault shows no account rows.

### Local gh

Each project card also has a **Local gh** checkbox ([project concept § Local
gh](../daemon/project-concept.md#local-gh)).

- Turning it on sends `SetProjectAccounts` with the GitHub assignment removed and Local gh set; the
  other providers' assignments are kept. Turning it off leaves no GitHub account assigned.
- While it is on, the **GitHub account picker is hidden**: the two sources never coexist.
- Each host row of the project then shows **that host's `gh` state** for the project's GitHub host (read
  from its git URL): *logged in to H as login*, *not logged in to H*, *gh not installed*, or *could not
  be read* with the reason. Each host is asked about its own `gh`, using the same host tooling probe the
  Hosts screen's [tooling cells](hosts-screen-tooling.md) use, asked for one GitHub host. A git URL that
  names no GitHub host is said so, not guessed. See
[Project concept § Account assignment](../daemon/project-concept.md#account-assignment).

## Main session

Each project card links to the project's **main** session
([project concept § Project-home session](../daemon/project-concept.md#project-home-session)) on the
card's primary host (the first host the project is listed on):

- **Set up main** when that host's row records no main → `#/sessions/project-home/<id>`, the sessions
  drawer's setup pane ([session drawer § Pinned main entry](session-drawer.md#pinned-main-entry)).
- **Open main** when it records one → `#/sessions/<homeSessionId>`.

The link is `project-main-session-link-<id>`. Main is configured in the drawer's setup pane, which
acts on the drawer's selected host: when that is not the card's primary host, the link reflects one
host and the pane acts on another.

## Deleted projects

A soft-deleted project ([Project concept § Renaming, deleting and restoring a
project](../daemon/project-concept.md#renaming-deleting-and-restoring-a-project)) is left out of the
list. **Show deleted projects** (`projects-show-deleted`) lists them too, each as a deleted card
(`project-deleted-<projectId>`): its name, who deleted it and when, and that its checkout, worktrees,
sessions and stacks are kept on disk. **Restore** (`project-restore-<projectId>`) sends
`RestoreProject` and refreshes the list; a refusal is shown on the card
(`project-restore-error-<projectId>`). A project is renamed and deleted from its
[settings pane](session-drawer.md#project-settings-pane) in the sessions drawer.

## Adding a project to a host

**`AddProjectToHost`** makes an existing project available on a target host while
**reusing its `project_id`**:

- Request carries `session_token`, the existing `project_id`, `name`, `git_url`,
  optional `main_branch_ref`, the target `daemon_instance_id`, and an optional
  `user_relative_path` for the per-host checkout location.
- The web addresses the **chosen target host directly** over the LiveKit common room
  (a client built for `daemon-<instanceId>` via the transport factory), rather than
  routing the RPC through the currently-selected daemon and relying on a second forward
  hop. The daemon still supports peer forwarding for other callers, but the web no longer
  double-hops. List/create RPCs continue to use the selected-daemon client.
- The add-to-host control exposes an **optional clone-location input** ("path relative to
  home"); its value is sent as `user_relative_path`. When left blank the target host's
  default base (`repos_base_path`, e.g. `~/repos/<name>`) is used. Each host row shows the
  host's advertised **base clone location**, sourced from the daemon's common-room
  advertisement (`repos_base_path`).
- The handling daemon **clones the repo** to the destination and writes a
  `projects.yaml` row with the **given `project_id`** (not a freshly minted UUID),
  tagging the returned `ProjectEntry` with that daemon's `daemon_instance_id`.
- The action is **idempotent**: if the target host already has a row for that
  `project_id`, the existing row is returned and no re-clone occurs.
- Only hosts reported by **`ListEligibleDaemons`** are valid targets; an
  unreachable/unknown target is rejected (`failed_precondition`).

## Cross-host visibility

For a project added to a remote host to appear in the list, aggregated
**`ListProjects`** must include rows from peer daemons. The existing merge
(`merge_listed_projects_with_peers`) is completed by implementing the real
LiveKit fan-out for **`EligibleDaemonSource::peer_project_entries`**: it calls each
discovered peer's **`ListProjects`** (with **`local_only = true`** to prevent recursive
fan-out) and tags returned rows with the peer's `daemon_instance_id`. A new
**`local_only`** flag on **`ListProjectsRequest`** returns only the local registry's rows
and skips the merge. A peer is asked with **`include_deleted = true`**, so a tombstone on any host
reaches the merge, which lists each project with its newest delete or restore event and hides it
when that event is a delete.

## Auto-provisioning on session start

Starting a session on a host that does not yet have the project's working copy no longer
fails. In **`StartSession`**, once the peer route resolves to **local**, the daemon runs
`project_provision::ensure_project_available_locally` before dispatching by session type:

- If the project is registered locally and its checkout exists on disk, it is used as-is.
- If registered but the checkout is missing, it is re-cloned from the stored `git_url`.
- If not registered locally, the daemon peer-discovers `(name, git_url)` (the same
  `EligibleDaemonSource` fan-out used by aggregated **`ListProjects`**), clones into the
  host's base location (`repos_base_path`/`<name>`), and registers it via
  `add_or_get_project_on` — reusing the logical `project_id`.
- If the project is unknown locally and on every peer, the start fails with `not_found`.

Clone failures surface as errors (no silent fallback). This makes "run this session over
there" work without a manual **Add to host** step first.

## Trust model

Consistent with existing multi-host behavior: any participant that can join the
LiveKit common room appears as an eligible daemon and can receive forwarded RPCs
(including the caller's `session_token`). The common room is treated as a trusted
peer group, not a cryptographically authenticated one.

**A secret that has to cross the room is encrypted for the host it is addressed to**, rather than
relying on that trust. The one such secret today is an ssh key's passphrase: the host publishes an RSA
public key with its question and the serving daemon encrypts a peer's answer under it, so the room
carries ciphertext. The answer is plaintext in three places — the operator's dialog, the serving
daemon between the answer and its encryption, and the addressed host — and never on the wire. Because
the serving daemon learns that key over this same unauthenticated channel, encryption alone bounds a
*passive* relay and not an active peer publishing its own key — the daemon pins each peer's key on
first sight, derives the fingerprint it shows from the key bytes rather than from the string
advertised beside them, and blocks loudly on a change. That makes an active substitution visible
rather than impossible, and it is the honest limit of this trust model, not a patch over it. See
[hosts-screen-add-key.md](./hosts-screen-add-key.md).

## Related documentation

- **[LiveKit common room: owned project count](livekit-participant-owned-projects.md)** — participant discovery + project registry presence
- **[Web terminal / common room](web-terminal.md#shared-livekit-room-livekitcommon_room)** — the shared LiveKit room
- **[Daemon project concept](../daemon/project-concept.md)** — per-user project registry (`projects.yaml`)
