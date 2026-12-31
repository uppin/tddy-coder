# flat-t4 n44: the project registry is a library (#flat-t4 44)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-projects` becomes a library: the store of `projects.yaml` over the filesystem port it is handed, and the rules of a project
  row. What is not that leaves the crate first.
- `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` then depend on a library. Their calls into the registry do not
  change.
- No behaviour of the daemon changes, and no RPC.

## Rows cut

| Row | From | To | How |
|---|---|---|---|
| P20 | `tddy-agent-launch` | `tddy-projects` | leaves by the correction of the class |
| P142 | `tddy-daemon-rpc` | `tddy-projects` | the same |
| P298 | `tddy-session-lifecycle` | `tddy-projects` | the same |
| P220 | `tddy-projects` | `tddy-core` | cut: no file of the crate names `tddy_core` any more, and a library may not have the edge |

P220 was not in the node map for this node. A library cannot keep it, so it goes here.

## How large it is

By grep on `20d785b36`:

- **137 files** outside `tddy-projects` name the registry's modules (77 of them in `tddy-daemon-rpc`, 22 in
  `tddy-session-lifecycle`, 19 in `tddy-agent-launch`, 17 in `tddy-daemon`). **None changes for that**: the paths stay.
- `DaemonSessionHost::new` is called in about 140 files. **None changes**: nothing new is injected.
- The entry points that move have few callers:

| Entry point | Files that call it |
|---|---|
| `resolve_remote_git_repo_path` | 2, and its own suite |
| `ProjectServiceImpl::new`, `build_project_entry` | `families.rs`, `tests/rpc_handlers_acceptance.rs`; the type is named in `tddy-daemon/src/runtime/tasks.rs` |
| `ProjectHandler` | `project/ports.rs`, `exec_tool/project_home_start_options.rs` |

- About 9 source files are edited and 7 move, with the manifests of 7 packages.
- **A compile-only implementer can do it.** Each step is a move or an import path. Nothing can be refused at run time that is not
  refused today.

## Boundaries

- Classes touched: `tddy-projects` (deep module → library), `tddy-projects/contract` (new, contract), `tddy-projects/api` (interface),
  `tddy-git/contract` (contract), `tddy-git/api` (interface), `tddy-daemon-kernel/config` (library), `tddy-agent-launch`,
  `tddy-session-lifecycle`, `tddy-daemon-rpc` (deep modules), `tddy-daemon` (wiring).
- Edges gained, all to libraries, contracts or interfaces: `tddy-projects` and `tddy-projects/api` → `tddy-projects/contract`;
  `tddy-projects` → `tddy-git/contract`; `tddy-projects/contract` → `tddy-git/contract`, `tddy-git-exec/contract`, `tddy-rpc`;
  `tddy-daemon-rpc` → `tddy-projects/api`.
- Edges lost by `tddy-projects`: `tddy-core`, `tddy-git/api`, `tddy-service-interface`, its own `:api`.
- No external crate new to the workspace, no new allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto. `tddy-remote-git-repo` keeps its name, its place on
  disk and its arguments; only the function that finds it moves.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-projects` | 796 / 1,945 | 640 / 1,740 |
| `tddy-projects:api` | 221 / 0 | 105 / 0 |
| `tddy-projects/contract` | new | 120 / 0 |
| `tddy-git:api` / `tddy-git/contract` | 160 / 304 | 60 / 405 |
| `tddy-daemon-kernel/config` | 1,734 / 1,022 | 1,765 / 1,080 |
| `tddy-daemon-rpc` | 27,078 / 22,707 (over the limit) | 27,205 / 22,720 |

`tddy-daemon-rpc` is over the limit already and gains the 127 lines of an adapter only it uses, beside the `WorkQueueServiceImpl` it
owns. Its treatment is the split order of the guide, not this PR.

## Placement

**Streak:** `#flat-t4`, node 44
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/projects-callers`
**Why standalone:** its need, #1582, is on `master`.

## Dependencies

It needs no open PR to compile. It should start after #1651, which edits the git contract and the same manifests:

| PR | Files expected to overlap |
|---|---|
| #1651 (n43, in progress) | `tddy-git/contract/src/lib.rs`, `tddy-git/api/mod.rs`; `handler_state.rs`; `tddy-daemon-rpc/src/project.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`; `Cargo.lock` |
| #1663 (n47c, in progress) | `crates.json`, _Corrections_ in `docs/dev/guides/flat-dependencies.md`, `Cargo.lock` |
| #1655 (n37b), #1661 (n34c), #1664 (n64b), planned | `handler_state.rs` (one line here), `Cargo.lock`; manifests of `tddy-agent-launch` and `tddy-session-lifecycle` only if this PR has to touch them |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P20.json`, `P142.json`, `P220.json` and `P298.json` are deleted. `guard_test` was run and fails on exactly those
  edges.
- No stubs are pushed.

## Green wave

After #1651. One lane.

## Plan

### 1. The ref rules go to the git contract

`tddy-git/api/refs.rs` moves whole to `tddy-git/contract/src/refs.rs`: string rules with no process, as `session_home_worktree_path`
is there. `tddy-git/api/mod.rs` offers them from the contract, as it offers `GitPlumbing`, so no caller changes. The registry needs one:

```rust
pub fn validate_chain_pr_integration_base_ref(s: &str) -> Result<(), String>;
```

### 2. The values and the port are a contract

New part `packages/tddy-projects/contract` (`tddy-projects-contract`). `api/project.rs` and `api/store.rs` move there unchanged:
`ProjectData`, `ProjectLifecycle`, `OrchestratorDefaults`, `AccountAssignment`, `refuse_if_deleted`, `GitProgram`, and

```rust
pub trait ProjectStore: Send + Sync {
    fn find_project(&self, projects_dir: &Path, project_id: &str) -> anyhow::Result<Option<ProjectData>>;
    fn find_project_by_ref(&self, projects_dir: &Path, project_ref: &str) -> anyhow::Result<Option<ProjectData>>;
    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>>;
    fn main_repo_path_for_host(&self, projects_dir: &Path, project_id: &str, host_key: &str) -> anyhow::Result<Option<String>>;
    fn effective_remote_name_for_project(
        &self, git: &GitProgram, plumbing: &dyn GitPlumbing, projects_dir: &Path, project_id: &str, repo_root: &Path,
    ) -> anyhow::Result<String>;
}
```

`GitPlumbing` is named from `tddy_git_contract`; it is the type `tddy-git/api` offers. `api/mod.rs` keeps `ProjectHandler` and offers
the rest from the contract, so the 54 files that name `tddy_projects_api::api` do not change.

### 3. What is no registry leaves the crate

| Item | From | To | Why there |
|---|---|---|---|
| `resolve_remote_git_repo_path() -> String`, with `tests/remote_git_repo_resolution.rs` | `project_provision.rs` | `tddy-daemon-kernel/config/src/remote_git_repo.rs` | it reads the environment and `current_exe()`; `resolve_vnc_binary_path` is there, and both callers depend on that library |
| `ProjectServiceImpl<H>`, `build_project_entry<H>(ProjectServiceImpl<H>) -> ServiceEntry` | `src/service.rs` | `tddy-daemon-rpc/src/project/service.rs` | it needs `:api` and `tddy-service-interface`, which a library may not name; only the RPC families use it |

Callers: `svc_ensure_project_available_for_start.rs` (`tddy-agent-launch`) and `handler_state.rs` (`tddy-session-lifecycle`) for the
first; `families.rs`, `project.rs`, `lib.rs`, `tests/rpc_handlers_acceptance.rs` and `tddy-daemon/src/runtime/tasks.rs` for the second.
`ports.rs` and `project_home_start_options.rs` take `ProjectHandler` from `tddy_projects_api::api`.

The unit `names_the_service_family_d_moves_to` builds a handler of 13 refusals to read one name. It becomes a test in
`rpc_handlers_acceptance.rs` over the real handler, with the same assertion.

### 4. The library

- `src/lib.rs` keeps `project_storage` and `project_provision`, and loses `api`, `ProjectHandler` and the service.
- `git_refs.rs`, `file_store.rs` and `project_storage.rs` name the two contracts.
- `ensure_project_available_locally` and `ensure_project_available_from_facilitator` ask `dest.exists()` of the disk directly. They ask
  `fs.metadata_follow(&dest).is_ok()` instead: the same answer, through the port they already take. `Fs::exists` is not that answer for
  a symlink, so it is not used.
- `BUILD.bazel` loses `has_api`, which would make the library depend on its interface. The files of `api/` stay in
  `workspace-cargo-files` by their own label.
- `crates.json`: `tddy-projects` is `library`, `tddy-projects-contract` is `contract`. The guide gets an entry under _Corrections_ with
  the reason and the rows.

### 5. Manifests and docs

- `BUILD.bazel` and `Cargo.toml` of the packages above. The new part goes into the root `Cargo.toml`, the root `BUILD.bazel` (package
  list and `workspace-cargo-files`) and `Cargo.lock`. `tddy-daemon-rpc` gains `//packages/tddy-projects/api:api`.
- `bazel/acceptance/`: the label of the moved suite, in the four lists that name it.
- `packages/tddy-projects/docs/project-service.md`: what is where; `packages/tddy-projects/contract/README.md`.

### Tests to run before a push

`bazel test` on `:all` of each package whose files change: `tddy-projects` (with `test-fs_port`), `tddy-projects/{api,contract}`,
`tddy-projects/whole/wiring-tests`, `tddy-git` (with `test-fs_port`), `tddy-git/{api,contract}`, `tddy-daemon-kernel/config`,
`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon` (each with its `test-fs_port`). By name, too:
`//tools/flat-dependencies:all`, `//packages/tddy-daemon:test-test_placement`, `//packages/tddy-daemon:test-unbundle_endpoint`,
`//packages/tddy-daemon-rpc:test-rpc_handlers_shape`. The four large packages go in batches of about 10 targets.

## Decisions

- **A library, not a wider port.** The callers use 19 functions of the registry, 11 of which write. A port for them means a store given
  to each host, and a refusal in each suite that starts a session on a project and was not given one: about 140 files build a host, and
  the compiler names none of them.
- **Is it a library?** The guide: stateless, no I/O, no domain decision of its own, seldom changed. The crate keeps nothing between
  calls. It reaches the disk only through the `Fs` it is handed, as the libraries `tddy-changeset-format` (which holds on-disk stores)
  and `tddy-worktree-service-rules` do. Git and the clone are a port and a closure of the caller. Its decisions are the rules of its own
  row: which ref, which remote, which row wins. In December its sources
  changed in eleven PRs: nine refactors or test work, and two features. Every crate it rebuilds then is one it rebuilds today. The weak point is the guide's
  line "a package that only has to be reached by others is no library"; the answer is that the code changed first, as for `tddy-graph`
  and `tddy-sandbox-recipes` (#1663). The orchestrator can overrule this before `/green`.
- **The whole crate, not a part `rules`.** A part would leave a deep module with one adapter in it, and change the import in 137 files.
- **The port and the values are a contract.** `FileProjectStore` implements `ProjectStore`, and a library may not depend on an
  interface.
- **The ref rules go to `tddy-git/contract`, not to a library `tddy-git/refs`.** The contract has path rules of this kind already; one
  function is needed, and a package for it has a cost in four manifests.
- **`:api` stays.** It holds `ProjectHandler`, and 54 files name it. Its only user of `ProjectHandler` is `tddy-daemon-rpc`; when n83
  settles the four adapters there, the `:api` can go. That is not needed to cut a row.
- **The adapter is moved, not removed.** `ProjectRpcHandler` could implement `ProjectService` itself. The other three families have the
  same pair, and n83 decides for all four.
- **`tddy-session-lifecycle` keeps its re-export of `project_storage`.** It is old, and #1664 edits the same file.
- **Self-review of the contract (2026-12-31):** commit 2 deletes four files. `guard_test` then names four edges and no other:
  `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` to `tddy-projects`, and `tddy-projects` to `tddy-core`; the three
  other targets of `//tools/flat-dependencies` pass. Each dependency that `tddy-projects` has today has an end in steps 1 to 4. Not
  proven until `/green` compiles it: that no unit of the crate uses the `tddy-core` edge under a feature, and that no caller outside
  this repository's grep names `tddy_projects::api`.

## TODO

- [ ] Rebase onto `master` after #1651; repeat the greps of _How large it is_.
- [ ] Steps 1 and 2.
- [ ] Step 3, then step 4.
- [ ] Manifests, `crates.json`, guide, docs; `lines.py`, and the numbers corrected here.
- [ ] Guard green with the four rows gone.
