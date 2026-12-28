# Flat dependencies: projects api and `ProjectStore` port (#flat-t4 2)

**Type**: Refactor
**Complexity**: 4/5

## Responsibility

New `packages/tddy-projects/api` (`tddy_projects_api`, `tddy_rust_api`, `has_api = True`): the project value
types, the handler trait and a `ProjectStore` port. Values, traits and one pure check; the file access, the
git probing and the YAML stay in `tddy-projects`. Callers receive the store from their wiring.

## Rows cut

- P42 tddy-app-debug -> tddy-projects
- P266 tddy-session-agents -> tddy-projects
- P252 tddy-session-activity -> tddy-projects
- P327 tddy-session-split -> tddy-projects
- P406 tddy-worktree-service -> tddy-projects
- T42 tddy-telegram-control -> tddy-projects (test-only)

## Boundaries

Out of scope (wave 2): agent-launch, session-lifecycle and daemon-rpc's own use of projects. They change only
where they construct a caller or call a signature that gains the store.

## Dependencies

None.

## Plan

### Types that move to `api/` (re-exported at their old paths)

- `AccountAssignment` (packages/tddy-projects/src/project_storage.rs:18)
- `ProjectData` (packages/tddy-projects/src/project_storage.rs:25), with `is_deleted`
- `ProjectLifecycle` (packages/tddy-projects/src/project_storage.rs:75), with `from_wire`, `newest`, private `last_event_at`
- `OrchestratorDefaults` (packages/tddy-projects/src/project_storage.rs:149), with the private serde helper `is_false` (packages/tddy-projects/src/project_storage.rs:164)
- `ProjectHandler` (packages/tddy-projects/src/handler.rs:21)
- `pub fn refuse_if_deleted(project: &ProjectData) -> Result<(), tddy_rpc::Status>` (packages/tddy-projects/src/project_storage/lifecycle.rs:169), a free function

`ProjectsFile`, `LocalGhWithGithubAccount` and `resolve_remote_git_repo_path` stay.

### `ProjectStore: Send + Sync`

Each method is the existing function with `fs` moved into the implementor.

- `fn find_project(&self, projects_dir: &Path, project_id: &str) -> anyhow::Result<Option<ProjectData>>`
  - from `pub fn find_project_on(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project_id: &str) -> anyhow::Result<Option<ProjectData>>` (packages/tddy-projects/src/project_storage.rs:254)
- `fn find_project_by_ref(&self, projects_dir: &Path, project_ref: &str) -> anyhow::Result<Option<ProjectData>>`
  - from `pub fn find_project_by_ref_on(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project_ref: &str) -> anyhow::Result<Option<ProjectData>>` (packages/tddy-projects/src/project_storage.rs:267)
- `fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>>`
  - from `pub fn read_projects_on(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>>` (packages/tddy-projects/src/project_storage.rs:181)
- `fn main_repo_path_for_host(&self, projects_dir: &Path, project_id: &str, host_key: &str) -> anyhow::Result<Option<String>>`
  - from `pub fn main_repo_path_for_host(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project_id: &str, host_key: &str) -> anyhow::Result<Option<String>>` (packages/tddy-projects/src/project_storage.rs:395)
- `fn effective_remote_name_for_project(&self, git: &GitProgram, projects_dir: &Path, project_id: &str, repo_root: &Path) -> anyhow::Result<String>`
  - from `pub fn effective_remote_name_for_project(git: &GitProgram, fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project_id: &str, repo_root: &Path) -> anyhow::Result<String>` (packages/tddy-projects/src/project_storage/git_refs.rs:16)

Implementor: `FileProjectStore` in `tddy-projects`, built from `Arc<dyn tddy_fs_contract::Fs>`, delegating to those functions.

Not added, because no production code of the six callers uses them (only their tests seed with the first two):

- `pub fn add_project_on(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project: ProjectData) -> anyhow::Result<()>` (packages/tddy-projects/src/project_storage.rs:216)
- `pub fn write_projects_on(fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, projects: &[ProjectData]) -> anyhow::Result<()>` (packages/tddy-projects/src/project_storage.rs:198)
- `pub fn effective_integration_base_ref_for_project(git: &GitProgram, fs: &dyn tddy_fs_contract::Fs, projects_dir: &Path, project_id: &str) -> anyhow::Result<String>` (packages/tddy-projects/src/project_storage/git_refs.rs:65)

### Callers

1. app-debug: `RegistryProjectSource::new` (packages/tddy-app-debug/src/eligibility.rs:40) takes the store in place
   of `fs`; wired in packages/tddy-daemon/src/runtime/mount_app_debug.rs:44.
2. session-activity: `pack_execution_resolver_from_sessions` (src/remote_git_pack_execution.rs:16) gains the store
   (wired in tddy-daemon/src/runtime/mount_entries.rs:209); `session_deletion` worktree cleanup, and so
   `delete_session_directory_on`, gains it (`_keeping_worktree` reads no registry). That reaches session-split and
   telegram-control's `chaining_and_listing.rs:425`, which gets the store from its deps.
3. session-split: `find_registered_project` (src/service_util.rs:70), `as_user_project_git` and
   `as_user_session_deletion` take the store; agent-launch, session-lifecycle and daemon-rpc pass it.
4. session-agents: `hosted_clone_start` reads it from `AgentRosterState`, which also carries the
   `tddy-remote-git-repo` path as a value (`resolve_remote_git_repo_path`, project_provision.rs:23, called by
   the wiring) in place of the call in `session_agent_clone.rs:882`.
5. worktree-service: `WorktreeServiceImpl` and `remote_git_service` take the store. The re-export
   `pub use tddy_projects::{project_provision, project_storage}` (src/lib.rs:18) goes. Its users are
   session-files `host_documents.rs:280` (takes the store; not a row of its own, so it must depend on
   `projects/api` only), session-agents (step 4) and four tddy-daemon tests (import `tddy_projects`).
6. Tests of worktree-service, session-activity and session-split use `ProjectData` from the api and, where they
   seeded `projects.yaml`, an in-memory fake store in their own test support.
7. telegram-control (T42): the unit test at workflow_spawn.rs:500 uses the api types. Two integration suites
   (`telegram_session_control_integration.rs`, `telegram_workflow_launch_acceptance.rs`) also import
   `tddy_projects` to write a real `projects.yaml`, which session-lifecycle's production code reads; they
   import the same functions through `tddy_session_lifecycle::project_storage`, as `src/` already does.
8. session-lifecycle's re-export (src/lib.rs:41) stays for wave 2.

## Verification

Bazel only, scoped: build each changed package and its direct dependants with `-Dwarnings`;
`//tools/flat-dependencies:all`; the structure tests of touched packages; `scripts/run-ci-script-checks.sh`;
rustfmt check.

## Decisions

- Signatures checked by the orchestrator against master before [G]: all match.
- The trait holds only what production code of the callers uses: no add, write or base ref.
- The `tddy_projects` re-export in `tddy-worktree-service` is gone; `tddy-session-files` takes the store too.
- The telegram integration suites seed through `tddy_session_lifecycle::project_storage` (row P358 exists).
- `FileProjectStore` is the file-backed implementor, in `project_storage`. Wave-2 crates construct it from their
  own `fs` where they call a signature that now takes the store, and change nothing else.
- The `tddy-remote-git-repo` path is resolved by the wiring and carried as a value (`remote_git_repo_path`).
- `tddy-projects/api` re-exports `GitProgram`, so implementors need no dependency of their own on git-exec.
- Tests of the cut crates use in-memory registries; `anyhow` became a dev-dependency where a fake needs it.
- `the_primary_checkout_via_shell` lost its `fs` parameter, which only read the registry.
- `tddy-telegram-control` passes no registry to `delete_session_directory_on`, so its production code is unchanged.
