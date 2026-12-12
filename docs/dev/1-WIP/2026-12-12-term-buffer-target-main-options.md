# Changeset: A target main agent's tmux session carries tddy's options

**Date**: 2026-12-12
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1222](https://github.com/uppin/tddy-coder/pull/1222) — `feature/term-buffer/target-main-options`
**Complexity**: 2 — one package (tddy-agent-launch); one command builder rewritten on top of an existing, tested shell fragment; stand-in-shell unit tests only, no new seam

## Prerequisites

| Entry | Verdict | Note |
|---|---|---|
| [2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md](../todo/2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md) | ✅ Closes | This node is that entry. Delete it at wrap. |
| [2026-11-28-agent-launch-tmux-tests-red-on-macos.md](../todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md) | ⚠ During | Real-tmux acceptance tests in `tddy-agent-launch` are red on macOS. This node's tests use the recording tmux and the login-shell stand-in in `target_tmux_tab/tests.rs`, which run on macOS (no `path_helper`). |
| [packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md) | ⚠ During | Unclaimed. The node edits `remote_agent_tmux_command`'s body there, net about −5 lines (one test and its stand-in helper move out). Re-measure at wrap; no split here. |
| [2026-11-03-detached-tmux-agent-output-is-not-recorded.md](../todo/2026-11-03-detached-tmux-agent-output-is-not-recorded.md) | — Unrelated | Recording gap; the larger history helps a target re-attach too. |

## Affected Packages

- **tddy-agent-launch**: [README.md](../../../packages/tddy-agent-launch/README.md) — `remote_agent_launch.rs::remote_agent_tmux_command`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-12-target-main-tmux-options.md](../../ft/daemon/1-WIP/PRD-2026-12-12-target-main-tmux-options.md)
- [docs/ft/daemon/terminal-sessions.md](../../ft/daemon/terminal-sessions.md) — target `run_in_tmux` Run and Resume bullets

## Summary

`remote_agent_tmux_command` makes the target main agent's `tddy-<session>` with #1218's
`target_tddy_tmux_session_fragment`, so it gets the placeholder window, `history-limit 10000` and
`mouse on`, then the agent's window. It then attaches with `attach-session` in place of
`new-session -A`.

## Background

#1218 recorded the gap. The orchestrator kept `remote_agent_tmux_command` out of #1218's scope
(2026-12-12), and the operator chose **continue** for it at the TODO gate (2026-12-12).

## Responsibility

- `packages/tddy-agent-launch/src/remote_agent_launch.rs::remote_agent_tmux_command(worktree,
  session_id, argv, env) -> String`. The signature is unchanged. Body: `cd <worktree> &&
  target_login_run("<target_tddy_tmux_session_fragment(tddy-<id>, Some(target_login_exec(argv,
  env)))>; exec tmux -T clipboard attach-session -t =tddy-<id>")`. The pattern is the one
  `target_tmux_tab_command` uses. Its doc comment is rewritten to match.
- Move the test that pinned the old command
  (`the_tmux_command_runs_the_agent_in_a_tmux_session_named_for_the_session_in_the_worktree` and
  its `printed_through_a_stand_in_tmux` helper) to `target_tmux_tab/tests.rs`, where the recording
  tmux lives. The recording tmux's `new-window` now runs its window command, as tmux would.
- Doc updates at wrap: `docs/ft/daemon/terminal-sessions.md`: confirm the Run bullet, and say that
  Resume makes the session again with tddy's options (no longer `new-session -A`). Update the
  `tddy-agent-launch` docs that name the main tmux command.

## Boundaries

- Does **not** change the re-attach command (`target_tmux_attach_command`), the tab commands, the
  pid source, the clipboard enable, Stop or Delete.
- Does **not** add the wait for a dropped client before attaching. That is n5.
- Does **not** touch the host's tmux code (`tddy-cli-sessions`).
- No new dependency.

## Placement

**Streak:** `#term-buffer` — n4 of 5
**Unit:** gh stack #1224: **n4** (#1222) · n5 (#1223)
**Base:** `master`. Planned on #1218, which merged (2026-12-12, `94e0d3a61`) during pass 2; rebased
onto master and retargeted.
**Why here:** consumes #1218's `target_tddy_tmux_session_fragment`, `TDDY_BOOT_WINDOW`,
`TDDY_TMUX_HISTORY_LIMIT` and its recording-tmux test harness, all on master now. It is the stack
root because n5 builds on this node's new command body.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n2 `tmux-mouse` (#1218) | `target_tddy_tmux_session_fragment(name, inner)`; the recording tmux + login-shell stand-in in `target_tmux_tab/tests.rs` | calls the fragment for `tddy-<id>` with the agent's login exec as `inner`; tests run the command under the recording tmux | change the fragment or its tab callers |

## Draft PR contract

No new symbol. `remote_agent_tmux_command` keeps its signature. The contract commit moves its pinning
test to the recording tmux with State B's expectations. Those fail on the old `new-session -A` body,
for the missing session creation.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** yes. #1218 has merged, and the tests are stand-in-shell unit tests.
**Concurrent with:** nothing open
**Blocks:** n5 `target-client-overlap`

    n2 (#1218) ⇒ n4 ⇒ n5

## Scope

- [ ] `remote_agent_tmux_command` makes the session with tddy's options when none lives, then attaches
- [ ] A live session is attached to unchanged
- [ ] Old stand-in test replaced by recording-tmux tests
- [ ] Feature doc Run/Resume bullets; TODO deleted at wrap

## Technical Changes

### State A

- `remote_agent_tmux_command` → `cd <wt> && $SHELL -lc 'exec tmux -T clipboard new-session -A -s
  tddy-<id> <target_login_exec>'` (`remote_agent_launch.rs:164-180`). It sets no option.
- Target tabs already run `target_tddy_tmux_session_fragment` then `attach-session`
  (`target_tmux_tab.rs:93-101`, `182-192`).

### State B

- The main command runs the same guarded creation as a target tab, then attaches. A live session
  is left as it is.

### Delta

| Package | Change |
|---|---|
| tddy-agent-launch | `remote_agent_tmux_command` body. The pinning test moves to `target_tmux_tab/tests.rs`. The recording tmux's `new-window` runs its command. |

## Testing Plan

Stand-in-shell unit tests in `target_tmux_tab/tests.rs` (recording tmux + login-shell stand-in, which
run on macOS):
- fresh target → the exact ordered tmux calls (creation, options, agent window, placeholder kill,
  attach); the agent ran in the worktree with its argument intact; no pid file written
- session lives → only `has-session` and the attach; the agent never ran

## Decisions

- **Reuse the tab fragment, not `new-session -A` plus options.** Options set after `new-session -A`
  would miss the first pane's `history-limit` (tmux applies it only to panes created after it is
  set). This is #1218's placeholder rationale.

## Progress

- 2026-12-12: planned (pass 1). Branch cut on #1218 `f57cd5057`.
- 2026-12-12: contract. **6e approved by the operator.** The two failing tests in
  `target_tmux_tab/tests.rs` fail on the old `new-session -A` command. A scratch implementation
  (fragment + attach) passed all 35 tests of the two modules and was reverted. The old stand-in
  test and its helper were removed from `remote_agent_launch.rs`; the first new test covers it.
- 2026-12-12: green (`e871c8a0d` + `d8a570c91`). `remote_agent_tmux_command` reuses the fragment
  and attaches. Two real-tmux findings fixed with it: the agent-pid read kept only panes tmux
  started with a command — the current-pane read could catch the placeholder's pid during
  creation, which `kill-window` then killed; and the acceptance rig's login-shell waits, as a
  real shell would, when tmux runs the placeholder pane's default command. Scoped gates green:
  484 lib tests, 19/19 `remote_agent_launch_acceptance`, clippy `-D warnings`, `cargo fmt`.
