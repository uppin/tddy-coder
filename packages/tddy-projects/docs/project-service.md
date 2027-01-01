# `project.ProjectService` (tddy-projects)

Ten RPCs for logical projects: list and create, add an existing project on another host, list
branches on the project's main checkout, set the default integration base ref, the accounts the
project uses and its orchestrator defaults, and rename, soft-delete and restore it. The proto is
`packages/tddy-service/proto/project.proto`; implementation modules are `project_storage.rs`
(with `project_storage/git_refs.rs` and `project_storage/lifecycle.rs`) and
`project_provision.rs` (extracted from `tddy-daemon` in `#unbundle` node 9). The crate is a library: it keeps nothing
between calls and reaches the disk through the filesystem port it is handed.

## The surface

| RPC | Purpose |
|---|---|
| `ListProjects` | Projects known to this daemon for the caller |
| `CreateProject` | Register a new project and its checkout |
| `AddProjectToHost` | Reuse a `project_id` on another daemon instance |
| `ListProjectBranches` | Branches visible on the project's main checkout |
| `SetProjectDefaultBranch` | Set the integration base ref, on the one host the request names |
| `SetProjectAccounts` | Replace the project's account assignments, on the one host the request names |
| `SetProjectOrchestratorDefaults` | Save the orchestrator composer's defaults, on the one host the request names |
| `UpdateProject` | Rename the project on every host owning it |
| `DeleteProject` | Soft-delete the project on every host owning it |
| `RestoreProject` | Clear the project's tombstone on every host owning it |

The handlers that serve these RPCs, and the `ProjectService` adapter over them (`build_project_entry`,
`ProjectServiceImpl`), live in [`tddy-daemon-rpc`](../../tddy-daemon-rpc/docs/architecture.md) (`src/project/`); this
crate owns the storage and the provisioning. The lookup of `tddy-remote-git-repo`
(`resolve_remote_git_repo_path`) is in `tddy-daemon-kernel/config`.

## The contract and the interface

`packages/tddy-projects/contract` (crate `tddy_projects_contract`) holds the value types (`ProjectData`,
`ProjectLifecycle`, `OrchestratorDefaults`, `AccountAssignment`), the pure check `refuse_if_deleted` and the
`ProjectStore` port. This crate names them from there, and `project_storage` offers them beside its functions.

`packages/tddy-projects/api` (crate `tddy_projects_api`) is what a deep module names, so that it does not depend on the
storage: the contract's names and the `ProjectHandler` trait.

`ProjectStore` carries what production callers outside this crate read: `find_project`,
`find_project_by_ref`, `read_projects`, `main_repo_path_for_host` and
`effective_remote_name_for_project`. It has no write method. `project_storage::FileProjectStore`
implements it over `projects.yaml` on a filesystem port; a program's wiring builds one and injects it.
The worktree service, the remote-git service, session deletion, pack execution, host documents, split
sessions, hosted agent clones and app-debug eligibility all take the port.

## Soft delete

`ProjectData.lifecycle` (`ProjectLifecycle`) is flattened onto the row as `deleted_at`, `deleted_by`
and `restored_at`, each skipped when absent. `project_storage` owns every write to it and to the name:

| Function | Does |
|---|---|
| `rename_project` | Sets `name` only |
| `mark_project_deleted` | Tombstones the row; an already deleted row keeps its first tombstone |
| `mark_project_restored` | Clears the tombstone and records `restored_at`; a live row is left as it is |
| `ProjectLifecycle::newest` | The winning lifecycle among one project's rows on several hosts: the newest delete or restore event; any event beats none; a tie is deleted |
| `adopt_project_lifecycle` | Writes another host's lifecycle into this row when it is newer |
| `find_deleted_project_matching` | A deleted row with the same `git_url` (trimmed) or checkout |
| `refuse_if_deleted` / `refuse_if_project_deleted` | `failed_precondition` naming a deleted project, for every path that starts new work |
| `validate_project_name` | The name rule `CreateProject` and `UpdateProject` share |

Each returns `None` (writing nothing) for a project this host does not register. `project_provision`
refuses a locally deleted row rather than provisioning it. The fan-out across hosts and the listing
reconciliation live in [`tddy-daemon-rpc`](../../tddy-daemon-rpc/docs/architecture.md).

## Account assignments

`ProjectData.accounts` is a list of `AccountAssignment { provider, account_id }` pairs: the accounts
this project uses, as minted by the credential vault on the host that stored them. An `account_id` is
unique only within its provider, so an assignment names both halves. The field is
`#[serde(default, skip_serializing_if = "Vec::is_empty")]`: a row with no assignment writes no
`accounts` key, a row without the key reads as empty, and a daemon that predates the field reads a
row that carries it. An empty list means no account is assigned; every operation that needs one
fails with that as its stated reason.

`SetProjectAccounts(session_token, project_id, accounts, daemon_instance_id)` **replaces the whole
list** (`project_storage::set_project_accounts`). It never merges, so two concurrent edits cannot
interleave into a set neither person chose, and an empty list returns the project to unassigned.
A project uses **one account per provider**: a list naming the same provider twice is refused with
`InvalidArgument`, and the message names the provider. The handler enforces the refusal for the
status code and storage enforces it as the invariant. An unknown `project_id` is an error.

The scope is the logical project, exactly as for `SetProjectDefaultBranch`: when
`daemon_instance_id` addresses a peer, or other hosts own the same `project_id`, the call is
forwarded to them (`forward_set_project_accounts` in
[`tddy_daemon_kernel::peer_calls`](../../tddy-daemon-kernel/docs/daemon-kernel.md#peer_calls--typed-rpcs-forwarded-to-a-peer)). An assignment forwarded
to a peer names an account that peer's vault may not hold; the resolver reports that state as
`UnknownOnThisHost`, not as unassigned.

### Local gh

`ProjectData.local_gh: bool` marks a project whose sessions take their GitHub identity from the
host's own `gh` login instead of a vault account. It is `#[serde(default, skip_serializing_if =
"is_false")]`: a project not using it writes no `local_gh` key, and a row without the key reads as
not using it, so rows written before the field existed read unchanged.

`SetProjectAccounts` carries the flag beside the list (`SetProjectAccountsRequest.local_gh`), and
`project_storage::set_project_accounts(dir, id, accounts, local_gh)` writes both in one replace. The
two sources can never both be in effect: a list that assigns a GitHub account together with
`local_gh` is refused with `InvalidArgument`, the message naming both and what to do ("a project that
uses local gh is assigned no github account; turn local gh off to assign one"). A refused call
leaves the row exactly as it was. Other providers' assignments are kept as sent. There is no
separate RPC for the toggle. `ProjectEntry.local_gh` (field 9) returns it on every response that
returns a project.

Like the accounts, the flag is stored on the host the request names. The assignment does not reach
the other hosts owning the project; see
[the open TODO](../../../docs/dev/todo/2026-10-14-project-account-assignment-reaches-one-host.md).
A session start forwarded to another host carries the source instead
([session identity](../../tddy-session-lifecycle/docs/session-identity.md#which-source-a-session-uses)).

`ProjectEntry.accounts` carries each project's assignments on every response that returns a
project, so `ListProjects` renders them without a second round trip.

This crate **stores** the assignment and does not depend on `tddy-credentials`. Interpreting it
against a vault is
[`resolve_account`](../../tddy-accounts/docs/accounts-service.md#resolving-a-projects-account) in
`tddy-accounts`.

## Home session

`ProjectData.home_session_id: Option<String>` is the session the project runs as its **main**
(project-home session) on this host. It is serialized `#[serde(default, skip_serializing_if =
"Option::is_none")]`: a project without main writes no key, and a row written by an older daemon
reads as `None`. Such a row's `home_agent` key is ignored on read (`ProjectData` has no
`deny_unknown_fields`) and not written back by the next write.
`project_storage::set_project_home_session(dir, id, Option<&str>)` records the id (`None` clears it,
writing no key) and errors on an unknown project, naming it, with nothing written. Its one writer is
`EnsureProjectHomeSession` in `tddy-agent-launch`, which records the main it starts and clears a
recorded main whose session no longer exists; this crate has no RPC that sets it.
`ProjectEntry.home_session_id` (field 11; field 10 and the name `home_agent` are reserved) carries it,
empty when main is not set up.

## Orchestrator defaults

`ProjectData.orchestrator_defaults: Option<OrchestratorDefaults>` stores the per-host defaults a
project's orchestrator sessions start with: `model`, `effort`, `provider_account_id` and
`session_type` (the `project_home_main` agent's session type on that host). Each field is
`#[serde(default, skip_serializing_if = "Option::is_none")]`, so legacy rows without `session_type`
or `orchestrator_defaults` read as `None` and leave the host's first capable agent selected.

`project_storage::set_project_orchestrator_defaults(dir, id, Option<&OrchestratorDefaults>)`
replaces the project's saved defaults on that host, writing `None` when passed `None` or when all
four fields are `None`, and errors on an unknown `project_id`. `ProjectEntry.orchestrator_defaults`
(field 12) returns them on every project response.

## Transports

Registered on the same daemon transports as the other split services (HTTP `/rpc`, LiveKit rooms,
local socket).

Product docs: [project-concept.md](../../../docs/ft/daemon/project-concept.md),
[projects-screen-multi-host.md](../../../docs/ft/web/projects-screen-multi-host.md).
