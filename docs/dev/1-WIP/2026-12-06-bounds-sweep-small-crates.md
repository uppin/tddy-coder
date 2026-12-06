# Changeset: `#bounds` sweep (1 of 3): split the five small oversized files and `tddy-metrics/src/lib.rs`

**Date**: 2026-12-06
**Status**: 🚧 In Progress (plan approved by the operator 2026-12-06; execution awaits the build slot)
**Type**: Refactor
**Complexity**: 2/5. Six files, each one or two seams, all engine `move_item`. Item 5 waits for #1168.

## Initial Discovery

[initial-discovery](./2026-12-06-bounds-sweep-small-crates-initial-discovery.md): the re-measurement,
the outlines and the engine state. Line numbers are approximate until execution re-anchors them
with `restructure anchors`.

## The `#bounds` sweep: three PRs by area (operator 2026-12-06)

`#bounds` deferred 14 code-issue records to its sweep node (n15). The operator chose **three PRs by
area**, each standalone off `master`. They run serially through the one build slot.

| PR | Branch | Items | Changeset |
|---|---|---|---|
| **#1172 (this)** | `feature/bounds/sweep` | 5 metrics, 6 coder, 7 log_follower, 8 tmux_reattach, 10 mount, 12 desktop lib | this file |
| #1173 | `feature/bounds/sweep-livekit` | 1 session_room, 2 peer discovery, 3 supervisor, 4 participant `run` | `2026-12-06-bounds-sweep-livekit.md` |
| #1174 | `feature/bounds/sweep-daemon-host` | engine `#[path]` fix, 9 project_home, 11 agent_tool_sockets, 13 connection_service, 14 `DaemonSessionHost::new` | `2026-12-06-bounds-sweep-daemon-host.md` |

**Execution order**: items 6, 7, 8, 10, 12 of this PR first, because they are cheap and prove the
engine path. Then LiveKit, then daemon host. This PR's item 5 comes last, after #1168 merges.

## Placement

- **Streak**: `#bounds`, sweep node n15. All of gh stack #1147 has merged, so there is no tail to sit
  on, and this PR is standalone off `master`.
- **Dependencies**: every `#bounds` node is inherited, all merged. **#1168 (n17, open)** edits
  `packages/tddy-metrics/src/lib.rs`, so item 5 is applied only after #1168 merges (rebase first, then
  re-measure). n17's own growth of that file is deferred here as well.

## Affected Packages

`tddy-remote-shell`, `tddy-agent-launch`, `tddy-cli-sessions`, `tddy-daemon`, `tddy-desktop`,
`tddy-metrics`. No dev doc changes: every public path stays reachable through the parent's
re-exports.

## Related Feature Documentation

None. This is a behaviour-preserving restructure, so there is no PRD.

## Summary

Each file loses one or two seams it already has, moved into a child module by the engine
(`move_item` carrying `name`, then further `move_item`s into it). There is no hand-moved code.
Callers keep their paths.

## Backlog

| # | Record (`packages/…/docs/code-issues/`) | Master (prod lines) | Deferred by |
|---|---|---|---|
| 5 | `tddy-metrics/…/oversized-file-lib.md` | 716 (1.43×), before #1168 | #1145 (`#bounds` 13/13) |
| 6 | `tddy-remote-shell/…/oversized-file-coder.md` | 549 | 2026-11-30, then `#bounds` |
| 7 | `tddy-agent-launch/…/oversized-file-log-follower.md` | 536 | #1141 (`#bounds` 9/13) |
| 8 | `tddy-cli-sessions/…/oversized-file-tmux-reattach.md` | 534 | #1141 (`#bounds` 9/13) |
| 10 | `tddy-daemon/…/oversized-file-mount.md` | 515 | #1128, deferred to the `#bounds` sweep |
| 12 | `tddy-desktop/…/oversized-file-lib.md` | 503 | #1145 (`#bounds` 13/13) |

## Technical Changes

There is one plan per file (and two for metrics), with `check --deep`, then an apply, then
`verify --against HEAD`, then a commit per plan.

| Item | Moves | Destination | Re-export | Parent after |
|---|---|---|---|---|
| 6 `coder.rs` | `impl RemoteShell for CoderShell` | `coder/remote_shell.rs` (`coder/` exists) | none (trait impl) | ~393 |
| 7 `log_follower.rs` | `remove_if_present_on`, `FollowOffset` + `Default` impl + impl, `write_atomically` | `log_follower/offset.rs` | `outside` | ~376 |
| 8 `tmux_reattach.rs` | `impl TmuxRun`, `classify_ended_main`, `MainExit`, `classify_main_exit` | `tmux_reattach/main_exit.rs` | `outside` | ~435 |
| 10 `runtime/mount.rs` | `bsp_session_resolver`, `chat_workspace_roots`, `operator_workspace_roots`, `start_watch_waker`, `start_automation_runner` | `runtime/mount/workspace_roots.rs` | none (private) | ~384 |
| 12 desktop `lib.rs` | `start_daemon`, both `#[cfg]` variants of `this_process_os_user`, `exit_on_sigterm`, `stop_daemon` | `daemon_host.rs` (crate-root child) | none | ~345 |
| 5 metrics `lib.rs`, plan 1 | `*Labels` structs, `LabelPairs` + impls, `RpcDurationBuckets`, `Counted`, `SeenGauge` | `labels.rs` | none (private) | |
| 5 metrics `lib.rs`, plan 2 | `limit_labels`, `gauge_value`, `LimitLabels`, `register_limit_family`, `LimitFamilies`, `encode_limits` | `limits.rs` | none | ~420 before #1168 |

- **Item 7**: tddy-agent-launch's `#[path]` declarations are gone (only comments mention them), so the
  `#[path]` engine defect should not bite here. `check --deep` proves it. A refusal stops the plan,
  and the operator is asked.
- **Item 12**: two same-named items sit under `#[cfg(target_os)]`. Anchor each with `--at`. If the
  engine refuses, stop and ask.
- **Item 5**: re-plan after rebasing onto the merged #1168. The new process-tree families may need a
  third seam.

## Callers

All moves go into child modules of the file being split, in the same crate. External paths are
kept by `outside` re-exports. Expected rewrites outside the target files: **none**.

## Baseline (at execution, once the build slot is granted)

Before the first plan, run once:
`./test -p tddy-remote-shell -p tddy-agent-launch -p tddy-cli-sessions -p tddy-daemon -p tddy-desktop -p tddy-metrics`.
Record the counts and the failing test **names**. Item 5 re-baselines `tddy-metrics` after the
#1168 rebase. After the last plan:

1. `./dev cargo fmt --check`
2. `./dev cargo clippy -p … --all-targets -- -D warnings`
3. the same `./test` run, with the failing set equal by name
4. the comment-line multiset
5. `restructure verify --against <pre-plan ref>`
6. the `/pr-wrap` 3.5 file-length gate on every touched file
7. `/analyze-code-issues`, which must add no record

## Decisions & Trade-offs

- PR shape: three PRs by area (operator, 2026-12-06).
- Behavioural tests: none beyond the baseline and gates (operator 2026-12-06: "No extra tests").
  gates. Pending the operator's confirmation in the plan review.

## Scope

- [ ] Baseline recorded (needs the build slot)
- [ ] Items 6, 7, 8, 10, 12: plan, check --deep, apply, verify, commit
- [ ] Item 5 after #1168 merges: rebase, re-measure, plan, apply
- [ ] Gate passes; each closed record deleted, with its final measurement in the changelog entry

## Final Checklist

- [ ] All 6 records deleted
- [ ] No new code-issue record
- [ ] Every engine defect hit at execution has a `docs/dev/todo/` entry; no hand-moved code
- [ ] `docs/dev/changesets/2026-12-06-bounds-sweep-small-crates.md` at wrap
