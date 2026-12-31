# flat-t4 n23e: the session room's git runs behind a port (#flat-t4 23e)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- Last of four PRs that cut the seven rows #1588 restored; the first is 23b, `feature/flat-t4/worktree-service-leftovers`.
- `tddy-daemon-livekit` measures a session room's checkout through a port of the worktree api, and stops naming
  `tddy-worktree-service`, tests included.
- No behaviour changes in a daemon: the same git commands run, under the same deadline.

## Rows cut

| Row | From | To |
|---|---|---|
| P120 | `tddy-daemon-livekit` | `tddy-worktree-service` |

`tddy-daemon-livekit` also names `tddy-livekit` (P117). That row is not this node's.

## Boundaries

- Classes touched: `tddy-daemon-livekit`, `tddy-worktree-service` (deep modules);
  `//packages/tddy-worktree-service/api:api` (interface); `tddy-daemon` (wiring); the wiring parts that build a registry.
- New package: `packages/tddy-daemon-livekit/whole/wiring-tests` (tests-only wiring).
- New edges: `tddy-daemon-livekit` -> `//packages/tddy-worktree-service/api:api`; the new part -> `tddy-daemon-livekit`,
  `tddy-worktree-service` and what its suites already use.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, the room protocol, the WIP ref.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-daemon-livekit` | 5,577 / 4,933 | 5,610 / 2,900 |
| `tddy-daemon-livekit/whole/wiring-tests` | - | 0 / 2,100 |
| `tddy-worktree-service:api` | 225 / 126 | 610 / 126 (with 23b and 23c) |

## Placement

**Streak:** `#flat-t4`, node 23b, slice 4 of 4
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-service-room-git`
**Why standalone:** 23b lands on `master` before this is implemented; it needs neither 23c nor 23d.

## Dependencies

Landing order: **#1629, #1633, #1634, 23b, then this PR**, before or after 23c and 23d. It needs `WorktreeMeasurement` and
the `remote_git` resolver types of 23b's api.

| PR | Shared files |
|---|---|
| 23b, 23c | `tddy-worktree-service/api`, the adapter |
| #1620, #1625, #1628, #1631 | manifests and `runtime/*.rs`; textual only, as far as their file lists show |

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P120.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

After 23b. May run beside 23c and 23d in a lane of its own.

## Plan

### 1. The api

In the module `host_worktrees`, beside `WorktreeMeasurement`; the methods have the signatures of `git_output`, `git_stdout`
and `git_stdout_with`:

```rust
/// Git in a checkout, each command killed at the caller's deadline.
pub trait BoundedGit: Send + Sync {
    fn output(&self, git: &GitProgram, root: &Path, args: &[&str], envs: &[(&str, &OsStr)], deadline: Instant) -> Result<Vec<u8>, String>;
    fn stdout(&self, git: &GitProgram, root: &Path, args: &[&str], deadline: Instant) -> String;
    fn stdout_with(&self, git: &GitProgram, root: &Path, args: &[&str], envs: &[(&str, &OsStr)], deadline: Instant) -> String;
}
/// What a session room measures its checkout with.
pub trait RoomGit: WorktreeMeasurement + BoundedGit {}
```

`GitHostWorktrees` implements both.

### 2. `tddy-daemon-livekit`

- `SessionRoomRegistry::new(git, fs, room_git: Arc<dyn RoomGit>)`. It hands the port to the poll (`poll.rs`,
  `poll/uncommitted.rs`), to `LocalCheckout` (`registry/opening.rs`, `checkout_measurement.rs`) and to the removal of the WIP
  ref (`registry.rs:350`). A constructor argument, so nothing can be missing at run time.
- `diff_between`, `changed_paths_between`, `write_wip_tree_within`, `tick_delta`, `publish_wip_ref`, `delete_wip_ref` take
  `room_git: &dyn RoomGit` first; none passes seven arguments with it.
- `session_room.rs` drops its re-export of `snapshot_worktree` and `snapshot_worktree_within`; only this crate's suites use it.
- `session_admission_service.rs` names `UserResolver` in the api.

### 3. Who builds a registry

`tddy-daemon/src/runtime/integrations.rs` (two sites), `session_room_acceptance.rs` and `session_sync_livekit_acceptance.rs`
(wiring parts of `tddy-session-lifecycle`), `session_room_livekit_acceptance.rs` and `livekit_integration_status.rs`
(`tddy-livekit-compat-tests`): each passes `GitHostWorktrees`. In the crate, the tests in `agent_room_ports.rs` and
`session_delta_stores.rs`, and `session_rooms_port.rs`,
`split_rooms.rs`, `session_room_wiring_acceptance.rs` build a registry that never measures and pass a double that panics.

### 4. Suites

`session_activity_delta_acceptance`, `session_activity_wiring_acceptance`, `worktree_activity` and
`session_room_not_a_repository_acceptance` run the real measurement and move to the new `whole/wiring-tests` with every
assertion. A suite of step 3 that turns out to measure moves too, and is added here.

## Decisions

- **A port, not a move of the runner into this crate**: `GetWorktreeSnapshot` in `tddy-agent-launch` takes the same
  measurement, and one deadline-bound runner is worth keeping.
- **A constructor argument**: the registry has two production call sites and few test sites, so the compiler can check it.
- **Four suites move rather than take a double**: they assert what git reports.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one row file and nothing else; every use of the crate in
  this package, tests included, is above; the row needs no change in how a target or another OS user is reached.

## TODO

- [ ] Api, adapter, registry and its callers.
- [ ] Four suites moved into the new part; README, `crates.json`, root `Cargo.toml` and `BUILD.bazel`.
- [ ] `lines.py`; numbers corrected here.
- [ ] `docs/session-room.md` of `tddy-daemon-livekit`.
- [ ] Guard green with the row gone.
