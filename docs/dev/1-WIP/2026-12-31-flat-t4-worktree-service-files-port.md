# flat-t4 n23c: worktree file reads behind a port (#flat-t4 23c)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- Second of four PRs that cut the seven rows #1588 restored; the first is 23b, `feature/flat-t4/worktree-service-leftovers`.
- The api of `tddy-worktree-service` gets the port `WorktreeFiles`: the reads that ask git what a worktree lists.
- `tddy-session-files` and `tddy-tool-engine` stop naming `tddy-worktree-service`, tests included.
- No behaviour changes in a daemon: the port's methods call the functions that are called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P278 | `tddy-session-files` | `tddy-worktree-service` |
| P370 | `tddy-tool-engine` | `tddy-worktree-service` |

P316, P37 and P256 are 23b's, P153 is 23d's and P120 is 23e's.

## Boundaries

- Classes touched: `tddy-worktree-service`, `tddy-session-files`, `tddy-tool-engine`, `tddy-daemon-rpc`,
  `tddy-session-lifecycle`, `tddy-agent-launch` (deep modules); `//packages/tddy-worktree-service/api:api` and
  `//packages/tddy-session-files/api` (interfaces); `tddy-worktree-service/rules` (library, made by 23b);
  `tddy-session-files/whole/wiring-tests` and `tddy-tool-engine/whole/wiring-tests` (tests-only wiring). No new package.
- New edges:
  - `//packages/tddy-session-files/api` -> `//packages/tddy-worktree-service/api:api`, which must not depend on it (it does
    not today, and 23b does not add it);
  - `tddy-session-files`, `tddy-tool-engine` -> the api and the rules of `tddy-worktree-service`;
  - the two wiring-test parts -> `//packages/tddy-worktree-service`.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, the git-listing gate itself.
- Size (`lines.py`, production / tests; "after" is an estimate and includes 23b):

| Package | Now | After, about |
|---|---|---|
| `tddy-session-files` | 4,599 / 1,971 | 4,620 / 1,930 |
| `tddy-session-files/whole/wiring-tests` | 0 / 1,244 | 0 / 1,300 |
| `tddy-tool-engine` | 11,781 / 10,629 (over the limit) | 11,775 / 10,590 |
| `tddy-tool-engine/whole/wiring-tests` | 0 / 204 | 0 / 270 |
| `tddy-worktree-service:api` | 225 / 126 | 590 / 126 |
| `tddy-worktree-service/rules` | - | 830 / 470 |

  Treatment of `tddy-tool-engine`: it gets smaller on both counts and takes nothing new. Splitting it is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 23b, slice 2 of 4
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-service-files-port`
**Why standalone:** 23b lands on `master` before this is implemented. The draft holds only the plan and the contract; it is
rebased onto `master` before `/green`.

## Dependencies

Landing order: **#1629, #1633, #1634, 23b, then this PR, then 23d.** It needs from 23b: the rules library with
`session_target`, the git-operation values and the size rows; `HostWorktrees` on the session host; the path edits in
`tddy-tool-engine`.

| PR | Shared files |
|---|---|
| 23b | `handler_state.rs`, `api/host_worktrees.rs`, the adapter |
| #1632 (n42, draft) | `tddy-daemon-rpc` only; no file in common except the manifest |
| #1620, #1625, #1628, #1631 | manifests; textual only, as far as their file lists show |

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P278.json` and `P370.json` are deleted. `guard_test` then fails on exactly those two edges.
- No stubs are pushed.

## Green wave

After 23b. One lane.

## Plan

### 1. The rules and the api

To `tddy-worktree-service/rules`, module `files`: `validate_rel_path_shape(rel_path: &str) -> Result<String, Status>`,
`canonicalize_root_on(fs: &dyn Fs, worktree_root: &Path) -> Result<PathBuf, Status>`, `WorktreeEntry`,
`WorktreeFileContent`, `MAX_WORKTREE_FILE_BYTES`, with their unit tests.

To the api, module `worktree_files`; the signatures are those of `git_listed_files`,
`list_worktree_directory_entries_on` and `read_worktree_file_utf8_on`:

```rust
pub trait WorktreeFiles: Send + Sync {
    fn listed_files(&self, git: &GitProgram, worktree_root: &Path) -> Result<Vec<String>, Status>;
    fn directory_entries(&self, git: &GitProgram, fs: &dyn Fs, worktree_root: &Path, rel_path: &str) -> Result<Vec<WorktreeEntry>, Status>;
    fn read_utf8(&self, git: &GitProgram, fs: &dyn Fs, worktree_root: &Path, rel_path: &str) -> Result<WorktreeFileContent, Status>;
}
```

`GitHostWorktrees` implements it, and `HostWorktrees` names it as a supertrait, so a host is given nothing more.

### 2. `tddy-session-files` (P278)

- `HostDocumentRoots` (in its api) gets `worktree_files: Option<&'a dyn WorktreeFiles>`. `resolve_host_document_on` asks it
  only for the scope `SESSION_WORKTREE`; without it that scope is refused by name. **The listing gate is never skipped**:
  a missing port reads no file.
- The owners of the roots get the port: `SessionFilesPorts` (`service.rs`, three sites), `HostFiles`, the ports of
  `svc_materialize_staged_attachment.rs` (two sites). `tddy-session-lifecycle` fills them from its `HostWorktrees`
  (`handler_state.rs`, `svc_session_files_ports.rs`). `tddy-daemon-rpc` (`item_file_ops.rs`, `item_files.rs`) reads only
  the scope of work-queue files and passes `None`.
- Path edits: `context_files/worktree_reach.rs`, `context_sync.rs`, `context_sync/{context_writes,manifest_gate}.rs` to the
  rules; `service.rs` (`MpscResultStream`) to the api.

### 3. `tddy-tool-engine` (P370)

- `ProjectHomePort::run_git_op` loses its default body, the only caller of the free function `run_git_op`. The
  one production port, `DaemonProjectHome`, already overrides it. The nine doubles of the suites get a body that panics
  naming the method; none runs a git operation.
- `ProjectHomePort` gets `fn worktree_files(&self) -> anyhow::Result<Arc<dyn WorktreeFiles>>`, beside `git_program`;
  `read_session_worktree` reads and lists through it. `DaemonProjectHome` answers the host's port or its named refusal.
- `execute_in_reach_on(fs, files: Option<&dyn WorktreeFiles>, reach, tool_name, args_json)`: the listing of another
  worktree comes through `files`. `ReadReach` keeps its `PartialEq` and holds no port. Without the port a path in another
  worktree is refused, and `Glob` drops it, as an unlisted path is today; the home, agent homes and granted paths need no
  port. Callers: `orchestrator_reach.rs` (one), and the unit tests of `reach.rs`.
- Path edits: `exec_tool_service.rs` (stream), `project_home_worktree_tools.rs` (`filesystem_space`) to the api. The
  target and git-operation values are repointed by 23b.

### 4. Suites

- `host_document_tests.rs`: the one test of the scope `SESSION_WORKTREE` moves to
  `tddy-session-files/whole/wiring-tests`; the rest stay and pass `None`.
- `reach.rs`: `a_git_ignored_file_in_another_worktree_is_refused` moves to `tddy-tool-engine/whole/wiring-tests`.
- `context_read_deadline_acceptance.rs` builds `SessionFilesPorts` and gets the real port.
- **New:** a session-worktree document without the port is refused by name; a path in another worktree without the port is
  refused.

## Decisions

- **Two rows in one PR**: both need the one port, and neither is reviewable as more than a few files alone.
- **Whole reads behind the port**, not only the listing: the order "listed first, then does it exist" is a security
  property of the reader, so it stays in one place. Alternative considered: readers in the library over a listing
  closure; it would let a caller pass a listing that was not git's.
- **The port arrives with the roots**, not as an eighth argument: `read_host_document_bytes_on` has seven.
- **`Option` in the roots**: the daemon-rpc callers read a scope that never lists a worktree.
- **Self-review of the contract (2026-12-31):** commit 2 deletes two row files and nothing else; every use of the crate in
  the two packages, tests included, is in 23b's path edits or above; neither row needs a change in how a target or
  another OS user is reached.

## TODO

- [ ] Rules module, api port, adapter.
- [ ] `tddy-session-files`, `tddy-tool-engine`, and the hosts that fill the port.
- [ ] Two tests moved; two refusal tests written.
- [ ] `lines.py`; numbers corrected here.
- [ ] `docs/agent-context-sync.md`, `docs/host-documents-and-attachments.md` of `tddy-session-files`, `docs/worktree-service.md`.
- [ ] Guard green with the two rows gone.
