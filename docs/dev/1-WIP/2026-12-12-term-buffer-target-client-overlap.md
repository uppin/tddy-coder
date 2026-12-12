# Changeset: A new client never races a dropped one into a target's tmux

**Date**: 2026-12-12
**Status**: 🚧 In Progress
**Type**: Bug Fix
**PR**: [#1223](https://github.com/uppin/tddy-coder/pull/1223) — `feature/term-buffer/target-client-overlap`
**Complexity**: 3 — one package (tddy-agent-launch); one shell fragment wired into three command builders; stand-in-shell tests for a bounded poll loop (a stand-in `sleep` keeps them instant); a real-tmux acceptance test loses its test-side settle; the race itself is not reproducible on demand

## Prerequisites

| Entry | Verdict | Note |
|---|---|---|
| [2026-12-12-killed-target-tmux-client-overlap-can-end-the-server.md](../todo/2026-12-12-killed-target-tmux-client-overlap-can-end-the-server.md) | ✅ Closes | This node is that entry's candidate mitigation, with the operator's forks. Delete it at wrap. |
| [2026-11-28-agent-launch-tmux-tests-red-on-macos.md](../todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md) | ⚠ During | `remote_agent_launch_acceptance.rs` is red on macOS, so the settle removal there is proven on CI (Linux) only. The decisive tests are stand-in-shell unit tests, which run on macOS. |
| [packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md) | ⚠ During | Unclaimed. One line in `remote_agent_tmux_command` (the fragment call). Re-measure at wrap; no split. |
| `target_tmux_tab.rs` size | ⚠ During | About 290 production lines, plus about 20 here. Under budget. |

## Affected Packages

- **tddy-agent-launch**: [README.md](../../../packages/tddy-agent-launch/README.md): `remote_agent_launch/target_tmux_tab.rs`, `remote_agent_launch.rs::remote_agent_tmux_command`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-12-target-tmux-client-overlap.md](../../ft/daemon/1-WIP/PRD-2026-12-12-target-tmux-client-overlap.md)
- [docs/ft/daemon/terminal-sessions.md](../../ft/daemon/terminal-sessions.md): target `run_in_tmux` and target tmux tabs

## Summary

A shell fragment, `wait_for_dropped_clients_fragment(name, polls)`, polls `tmux list-clients -t =<name>` on
the target until it lists nothing, for up to 100 polls of 0.1 s. At the bound it warns on stderr and
continues. It runs first in the three commands that attach to tddy's own target tmux sessions.

## Background

See the PRD. The operator's decisions (2026-12-12): wait for **no client** listed; at the bound,
**attach anyway with a warning** (fallback consent).

## Responsibility

- `packages/tddy-agent-launch/src/remote_agent_launch/target_tmux_tab.rs`:
  - `pub(crate) const DROPPED_CLIENT_WAIT_POLLS: u32 = 100;`
  - `pub(crate) const DROPPED_CLIENT_POLL_SECONDS: &str = "0.1";`
  - `pub(crate) fn wait_for_dropped_clients_fragment(name: &str, polls: u32) -> String`. This is
    the loop `n=0; while [ -n "$(tmux list-clients -t '=<name>' 2>/dev/null)" ]; do if [ "$n" -ge
    <polls> ]; then echo 'tddy: a client is still attached to tmux session <name>; attaching
    anyway' >&2; break; fi; n=$((n+1)); sleep 0.1; done`. The tests pin the calls it makes and the
    warning's exact text; every name is shell-quoted. `polls` is a parameter so the bound test can
    run 3 polls: 100 polls under the stand-ins cost ~17 s of process spawns on macOS.
  - `target_tmux_attach_command` (every re-attach) and `target_agent_tmux_tab_command` (agent tab
    start and Resume) run it first, with `DROPPED_CLIENT_WAIT_POLLS`.
- `packages/tddy-agent-launch/src/remote_agent_launch.rs::remote_agent_tmux_command` (main start and
  Resume, as n4 left it) runs it first, with `DROPPED_CLIENT_WAIT_POLLS`.
- `packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs`:
  `a_second_launch_in_tmux_re_attaches_to_the_running_agent` drops #1218's test-side settle (the
  `eventually_awaiting` on `list-clients`), because the relaunch now waits itself. It keeps the
  assertion that the session outlived the stop.
- Doc updates at wrap: `docs/ft/daemon/terminal-sessions.md` (Run, Dropped connection, Resume,
  Daemon start, agent tabs: the wait and its bound), and the `tddy-agent-launch` docs naming these
  commands.

## Boundaries

- Does **not** touch `target_tmux_tab_command` (a person's session, `tmux-new`): no wait there.
- Does **not** change the host tmux paths (`tddy-cli-sessions`, host re-attach).
- Does **not** move the wait into the daemon (a separate `RemoteShell::exec`). See *Decisions*.
- No new dependency.

## Placement

**Streak:** `#term-buffer`, n5 of 5
**Unit:** gh stack #1224: n4 (#1222) · **n5** (#1223)
**Base:** `feature/term-buffer/target-main-options` (n4, #1222)
**Why here:** it edits n4's new `remote_agent_tmux_command` body and n4's two main-agent tests.
#1218's recording-tmux harness and acceptance-test settle, which it also consumes, merged to master
(2026-12-12) during pass 2.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n2 `tmux-mouse` (#1218) | the target tab commands with the creation fragment; the recording tmux; the acceptance test's settle | prepends the wait to the agent tab and re-attach commands; extends the recording tmux; removes the settle | change the creation fragment |
| n4 `target-main-options` | `remote_agent_tmux_command` = creation fragment + attach; its two recording-tmux tests | prepends the wait; adds the `list-clients` call to those tests' expectations | change what the main command creates |

## Draft PR contract

The first push publishes `DROPPED_CLIENT_WAIT_POLLS`, `DROPPED_CLIENT_POLL_SECONDS` and
`wait_for_dropped_clients_fragment` (body `todo!("TODO(target-client-overlap): …")`), unwired. It
also publishes every test below with State B's expectations. The new tests fail because the
commands never list clients. The tests updated to State B fail on their missing `list-clients`
call. The guard passes.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n4 is green. Its tests expect n4's creation calls.
**Concurrent with:** nothing open
**Blocks:** nothing

    n2 (#1218) ⇒ n4 ⇒ n5

## Scope

- [ ] Wait fragment (bounded poll, warning at the bound)
- [ ] Wired into the re-attach, main agent and agent tab commands; not the person's tab command
- [ ] Recording tmux answers `list-clients`; stand-in `sleep`
- [ ] Acceptance test's settle removed
- [ ] Feature doc updates; TODO deleted at wrap

## Technical Changes

### State A

- Every target attach is immediate: `target_tmux_attach_command` → `exec tmux -T clipboard
  attach-session -t =<name>`; the main command and the agent tab command make the session when none
  lives, then attach.
- #1218 settled the race in the test only (`remote_agent_launch_acceptance.rs`, `eventually_awaiting`
  on `list-clients` before the relaunch).

### State B

- The three tddy-session commands poll `list-clients` first, inside the same remote command, bounded
  at 100 × 0.1 s, with a stderr warning at the bound.

### Delta

| Package | Change |
|---|---|
| tddy-agent-launch | fragment + 2 constants in `target_tmux_tab.rs`; three command builders prepend it; recording tmux answers `list-clients` and gains a `sleep` stand-in; tests; acceptance settle removed |

## Testing Plan

Stand-in-shell unit tests in `target_tmux_tab/tests.rs`. The recording tmux answers `list-clients`
with a client for the first `FAKE_ATTACHED_POLLS` calls. A stand-in `sleep` logs its call and
returns at once, so the 10 s bound costs nothing.

- re-attach: a client listed twice → `list-clients`, `sleep 0.1`, ×2, then `list-clients`, then the attach; no stderr
- re-attach: nothing listed → `list-clients`, attach
- the fragment with a bound of 3, a client that stays → 4 `list-clients`, 3 pauses, the exact warning on stderr, the attach
- main agent command: waits before `has-session`
- agent tab command: waits before `has-session`
- guard: a person's tmux tab never lists clients
- updated to State B: n4's two main-agent tests and the three agent-tab recording tests
- left to `/green`: the agent-tab exact-string test
  (`an_agent_tab_makes_its_session_with_tddys_options_or_attaches_with_forwarding_enabled`). It pins
  the whole command's text, so it takes the fragment's final text.

## Decisions

- **The wait runs inside the remote command, not as a daemon-side `RemoteShell::exec` poll.** A
  Coder `coder ssh` call costs ~7 s, and the operator wants a target resume to become one remote call
  (memory, 2026-12-04). A daemon-side poll would add at least one more call to every attach. In the
  command, the poll is free and runs exactly where the race is. The cost: the bound's warning goes
  to the terminal (stderr of the transport client), not the daemon log.
- **No client listed** (operator, 2026-12-12), not "no dead client": a dropped client being torn
  down is still alive and is exactly the overlap.
- **At the bound, attach anyway with a warning** (operator, 2026-12-12; fallback consent recorded).
- **Bound 100 × 0.1 s = 10 s.** It is about a Coder launch's start timeout, and well past what #1218's
  test settle needed.

## Progress

- 2026-12-12: planned (pass 1). Branch cut on n4's contract `0272dcc32`.
- 2026-12-12: contract. **6e approved by the operator**, including the in-command wait (warning in
  the terminal, not the daemon log). Five new tests fail because no command lists clients; the
  bound test fails on the `todo!()` body; the guard passes. Five existing tests now expect the
  wait. With n4 and n5 implemented in scratch, 40 of 41 tests in the two modules passed; the one
  left is the agent-tab exact-string test, which `/green` updates. The scratch code was reverted.
  The acceptance test's test-side settle is dropped; that test runs on CI only (red on macOS).
- 2026-12-12: green. Fragment implemented and wired into the re-attach, main-agent and agent-tab
  commands; the exact-string test pinned with the wait prepended. The 20-run flakiness proof
  caught a test-harness race, not the wait: the recording tmux's stubs were written with
  `std::fs::write`, and a sibling test's fork carried the write fd into a non-exec'ing child, so
  the stub's exec answered `ETXTBSY` and the command under test ran nothing (1 in 20, then 1 in
  30 runs; 0 in 60 isolated). Fixed at the write site with
  [`write_executable_script`](../../packages/tddy-testing-commons/src/stub_scripts.rs) — the
  `#1051` fix for the same race — and the proof re-run: 50 of 50 module runs green. Scoped gates:
  `./test -p tddy-agent-launch` green, `cargo clippy -p tddy-agent-launch --all-targets -D
  warnings` clean, `cargo fmt -p tddy-agent-launch --check` clean.
