# Worktrees module (`tddy_worktree_service::worktrees`)

## Role

Library helpers for the Worktrees manager feature: parse **`git worktree list`**, persist per-project worktree statistics, validate client-supplied paths against a repository root (lexical normalization), and remove secondary worktrees via **`git worktree remove`**.

## Public API (summary)

| Item | Role |
|------|------|
| **`WorktreeListRow`** | Parsed row: **`path`**, **`branch_label`**, optional **`lock_path`**. |
| **`WorktreeStatSnapshot`** | Serializable snapshot for cache files: disk bytes, diff stats, timestamps, **`stale`**. |
| **`WorktreePathError`** | **`OutsideRepoRoot`** when lexical resolution leaves the repo prefix. |
| **`parse_git_worktree_list`** | Parses non-porcelain **`git worktree list`** stdout. |
| **`projects_stats_cache_root`** | Root directory; honors **`TDDY_PROJECTS_STATS_ROOT`**. |
| **`validate_worktree_path_within_repo_root`** | Lexical **`..`** / absolute resolution; no filesystem canonicalize. |
| **`WorktreeStatsCache`** | **`new`**, **`refresh_stats_for_project`**, **`list_cached_stats`**, **`invalidate_project`**. Test-only atomic **`test_git_diff_invocations`** counts refresh-side diff/stat work; list path does not re-run diff. |
| **`WorktreeNumstat`** | Parsed `git diff --numstat HEAD`: **`paths`**, **`changed_files`**, **`lines_added`**, **`lines_removed`**. |
| **`git_diff_numstat`** | Runs and parses that diff. Shared with `session_room`, so a session room and the Worktrees screen can never quote different totals for one checkout. Paths arrive as git presents them — C-quoted for non-ASCII, `{old => new}` for renames — so they are display-only. |
| **`RemoveWorktreeError`** | **`GitFailed`**, **`NotListed`**, **`CannotRemovePrimary`**, **`Io`**. |
| **`remove_worktree_under_repo`** | Validates membership via **`git worktree list`**, blocks primary row, runs **`git worktree remove`**. |
| **`force_remove_worktree_under_repo`** | **`git worktree remove --force`** while the path is there, then **`prune`**; then checks the worktree is neither on disk nor in **`git worktree list --porcelain`**. For a caller that already established nothing would be lost (a confirmed session close). |
| **`path_is_present_on`** | Whether a path is on disk; only "no such file" is absent, and a path that cannot be looked at is the error. |
| **`CleanWorktreeError`** | **`GitFailed`**, **`NotListed`**, **`CannotCleanPrimary`**, **`Io`**. |
| **`clean_worktree_under_repo`** | Validates membership via **`git worktree list`**, blocks primary row, runs **`git clean -fdx`** in the worktree (reclaims disk without removing it). Mirrors **`remove_worktree_under_repo`**. |
| **`WorktreeSizeStatus`** | Size lifecycle: **`None`** (never calculated), **`Calculating`**, **`Cached`**. |
| **`WorktreeSizeState`** / **`WorktreeSizeUpdate`** | Current state / a published transition (`status`, `disk_bytes`, `calculated_at_unix_ms`, and the `filesystem_free_bytes` / `filesystem_total_bytes` of the filesystem holding the worktree, measured in the same walk; the update also carries `path`). |
| **`WorktreeSizeCalculator`** | **`new(root, permits)`** / **`with_sizer(root, permits, sizer)`**; **`state`**, **`enqueue`**, **`subscribe`**, **`snapshot`**. Lazy, semaphore-bounded per-worktree disk-size lifecycle (see below). |
| **`project_worktree_snapshot(main_repo, calculator, project)`** → `Vec<WorktreeSnapshotRow {diff, size}>` | Every worktree's diff summary with the size state `calculator` holds now; starts no walk. `StreamWorktreeStats`' first frame and the project-home `ListWorktrees` tool both read it, so they cannot disagree. |
| **`DAEMON_SIZE_WALK_PERMITS`** | The daemon-wide cap (2) on concurrent size walks. |

`worktrees.rs` holds listing, the path policy, remove and clean, and re-exports by name what lives in
its sibling modules, so every `worktrees::…` path resolves: `worktree_sizes.rs` (the size calculator
and its sizes file), `worktree_stats_cache.rs` (`WorktreeStatsCache` and its cache file) and
`worktree_diff.rs` (numstat, diff rows, `project_worktree_snapshot`).

## Bazel caches (`bazel_cache`)

Bazel's output base for a worktree lies outside it, so removing the worktree does not free it.
`remove_worktree_under_repo`, `force_remove_worktree_under_repo` and `clean_worktree_under_repo` call
**`bazel_cache::release_on_this_host(worktree)`** once they have succeeded;
`target_worktrees::{force_remove_worktree_via_shell, remove_session_worktree_via_shell,
clean_target_worktree}` call **`bazel_cache::release_via_shell(shell, worktree)`**, which reaches a session
target or another OS user's account. A worktree left intact is not released. Neither call returns an error:
a cache that could not be deleted is logged and costs disk, not the removal.

**`bazel_cache::collect_periodically()`** collects this host's orphaned output bases and aged disk-cache
entries every hour. `tddy-daemon` runs it with its other background loops.

All of them run `src/bazel_cache_gc.sh`, embedded with `include_str!`. It is POSIX `sh` for Linux and macOS,
because it is also sent over a shell to machines with no checkout and no tddy binary (`sh -s -- release
<worktree>`, the script on stdin), and is linked as `scripts/bazel-cache-gc.sh`. What it deletes and its
settings: [bazel.md § Keeping them from filling the disk](../../../docs/dev/guides/bazel.md#keeping-them-from-filling-the-disk).
Two of its rules matter to a caller:

- An output base is renamed to `<md5>.tddy-expunged.<pid>` before it is deleted. `release` deletes it in the
  background; what an interrupted deletion leaves is finished by the next `sweep`.
- A server counts as running only when the process in `server/server.pid.txt` names this output base in its
  command line, so a reused pid does not keep an orphan for ever. A `ps` that cannot answer counts as running.

## Lazy per-worktree disk size (`WorktreeSizeCalculator`)

The expensive directory-size walk is computed **lazily, per worktree, and centrally rate-limited** rather than in the eager project-wide sweep of `WorktreeStatsCache`:

- A single **daemon-global `tokio::sync::Semaphore`** (default **2** permits) bounds concurrent walks across all projects/worktrees. The permit is acquired **inside** each spawned walk, so all enqueues start immediately and only `permits` walks run at once.
- **`enqueue`** marks the worktree `Calculating` and broadcasts it, de-duplicates an already-in-flight walk, runs the injected sizer (prod: `directory_size_bytes_best_effort`) and the free-space measurement (`filesystem_space::local_filesystem_space`, a `df -Pk` beside the walk) under `spawn_blocking`, then persists the size — with the filesystem's free/total bytes beside it — and only after that marks `Cached` (bytes + `calculated_at_unix_ms` + the measured pair) and broadcasts, so a reader that sees `Cached` and opens a fresh calculator finds the size on disk. No lock is held across an `.await`.
- **`subscribe(project)`** returns a `tokio::sync::broadcast::Receiver<WorktreeSizeUpdate>`; **`snapshot(project)`** returns every known worktree's state (the stream's first frame). **`state`** reads memory, lazily falling back to the persisted file so a fresh calculator reports `Cached` without re-walking.
- The `git diff` summary (changed files, ±lines) is unchanged — only the size walk is lazy/status-tracked.

`WorktreeServiceImpl` wires an `Arc<WorktreeSizeCalculator>` (shared with the daemon's session host through `worktree_size_calculator()`, so the project-home worktree tools read the same state; `service::project_main_repo_on_host` is the main-repo resolution both use) and exposes it over the streaming `StreamWorktreeStats` (snapshot + per-worktree `Calculating→Cached` increments, via `MpscWorktreeStatsStream`) and the membership-gated unary `CalculateWorktreeSize`; `ListWorktreesForProject` overlays the size status/timestamp while retaining its eager `disk_bytes` walk as a cache fallback.

## Persistence layout

```
{TDDY_PROJECTS_STATS_ROOT or ~/.tddy/projects}/{sanitized_project_id}/worktree_stats.json   # eager stats cache
{TDDY_PROJECTS_STATS_ROOT or ~/.tddy/projects}/{sanitized_project_id}/worktree_sizes.json   # lazy per-worktree sizes
```

**`sanitized_project_id`** replaces **`/`**, **`\`**, **`:`** with **`_`**.

## Logging

Uses the **`log`** crate (**`debug!`**, **`info!`**, **`warn!`**) for parse, cache, and git subprocess outcomes.

## Tests

- Unit tests in **`src/worktrees.rs`**: parser fixtures; path policy.
- Integration tests in **`tests/worktrees_acceptance.rs`**: cache counter semantics (requires **`git`**).
- **`tests/worktree_size_calculator_acceptance.rs`**: `WorktreeSizeCalculator` status model, `None→Calculating→Cached` transitions, semaphore-bounded concurrency (=2), persistence-without-recompute, persisted-before-published (a reload at the moment `Cached` arrives), single-worktree isolation, de-dup, snapshot.
- **`tests/stream_worktree_stats_rpc.rs`**: `StreamWorktreeStats` snapshot + increment + `CalculateWorktreeSize` membership gate.

## Feature documentation

- [Web Worktrees manager](../../../docs/ft/web/worktrees.md)
