# oversized-file: runner.rs

**Location:** `packages/tddy-sandbox-runner/src/runner.rs`
**Category:** oversized-file
**Detected:** 2026-09-26 by `structural audit` — `/pr-wrap` step 3.5 file-length gate on PR #545
**Metrics:** **2,235 production lines** (2026-11-07, after #832) (counted to the module-level `#[cfg(test)]`) · budget 500 · **4.5× over**
**Thresholds breached:** length 2,742 > 500
**Restructure:** required — `extract_module --to_file`, `/code-restructuring` territory
**Status:** Open — regressed 2026-12-29, unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-26 | 2,610 | first detection, at PR #545's merge-base |
| 2026-09-26 | 2,611 | +1 in PR #545 — **two prose comments only** ("the five …" → "the six …"), no code. Recorded because the gate attributes growth whatever its size, and because a one-line delta is the clearest possible evidence that this file's size predates that change |
| 2026-10-01 | 2,639 | **worse** by 28 over master's 2,611 in PR #560 (`#agent-worktree` 1/4): `call_tool(conversation_id, …)` and the `ConversationWorktree` relay arm. The jail-side root and session binding live in `conversation_root.rs` |
| 2026-10-22 | 2,698 | **worse** by 59 in PR #670 (`#provider-route` 9/9): the `--agent-kind opencode \| muse` dispatch arm (+20; the PTY spawn itself is in the new `harness_pty.rs`), and two pre-existing relay fixes — `acknowledge_attach` (+17) and `release_outbound` with its two call sites (+17) — plus `pub(crate)` on the PTY helpers `harness_pty.rs` reuses. Not split in #670: the orchestrator scoped decomposition to files the PR pushed past 500, and this one was 5.2× over before it |
| 2026-10-25 | 2,742 | **worse** by 44 in PR #762 (`#term-snapshot` 3/4): the terminal backlog carries `TerminalBacklogItem::{Output, Resized}`, `push_terminal_size`, and the generic and claude PTY threads report the size after `openpty` and after each accepted resize. Split deferred with the developer's consent (code issues may be deferred in `#term-snapshot`) |
| 2026-11-02 | 2,799 | **worse** by 57 in PR #792 (`#agent-tools` 3/12): `--egress-policy` / `--egress-tool` args, `runner_egress_guard`, `start_egress_shim_for_policy` (a `none` policy starts no shim), the guard threaded through the shim's CONNECT and HTTP-forward paths, and the PTY proxy env made optional. The policy check itself lives in the new `egress_policy.rs`. Not split: the file is stack-shared with every later `#agent-tools` node, so a split is deferred to after the stack lands (pr-wrap step 3.5) |
| 2026-11-02 | 2,847 | **worse** by 48 in PR #794 (`#agent-tools` 5/12): `--exec-plan` threads an `ExecPlan` through `run_sandbox_runner_inner` (245 → 261 lines), `ChildEnv` on the generic PTY thread, `notify_when_the_process_exits` (folds a duplicated block), and four helpers widened to `pub(crate)` for the new `exec_plan.rs`, where the mode's own logic lives. Not split: stack-shared, and deferred to the #agent-tools sweep node (developer, 2026-11-02) |
| 2026-11-03 | 2,854 | **worse** by 7 in PR #796 (`#agent-tools` 7/12): the in-jail tool-IPC server relays `tddy_service::session_activity::IN_JAIL_RELAYABLE_HOOK_REPORTS` (`ReportSessionStatus`, `ReportAgentActivity`) to the host through `relays_to_the_host`, and the hand-built `spawn_runner_cursor` daemon path is gone. Not split: stack-shared, and deferred to the #agent-tools sweep node (developer, 2026-11-02) |
| 2026-11-03 | 2,240 | **better** by 614 in PR #799 (`#agent-tools` 10/12): the agent modes are deleted (`spawn_claude_pty`, `spawn_cursor_pty`, the agent flags, the opencode/muse dispatch arm and `harness_pty.rs`); +10 back for `notify_when_the_process_exits` waiting on a detached thread instead of `spawn_blocking`. Still 4.5× over. Not split: deferred to the #agent-tools sweep node (developer) |
| 2026-11-07 | 2,235 | **better** by 5 in PR #832 (`#agent-tools` 24/28): the vestigial `--model` argument is deleted from `SandboxRunnerArgs`. Still 4.5× over. Not split: this PR did not grow it |
| 2026-12-26 | 2276 | unchanged (2276 → 2276): `#flat-deps` 12/15 (#1382) passed the `Fs` port through a call here and did not grow the file |
| 2026-12-26 | 2277 | **worse** by 1 (2276 → 2277): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 2277 → 2287 | #1456 (`#flat-api` 1/9): touched by it and grown by 10 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of this streak. Still over budget, stays open |
| 2026-12-29 | **worse** by 3 (2287 → 2290): `#flat-t4` 3 (#1540), signature growth: `run_workspace_tool_runner` takes a `TasksFactory` from its wiring. Split deferred: a no-behaviour-change dependency cut, under 5 lines |
| 2026-12-28 | 3239 → 3236 | **better, not closed** — #1544 (`#flat-t4`): values moved to the crate's `:api` and wiring; nothing else split |
| 2026-12-30 | 2294 → 2303 | **worse** by 9 in #1594 (`#flat-t4` 31), counted to the first `#[cfg(test)]`: the in-jail executor holds the injected `ExecTools` port. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-exec-tools-injection-grew-oversized-files.md) |
| 2026-12-31 | 2306 → 2306 | unchanged in #1623 (`#flat-t4` 47): one type path (`ExecPlan` from the crate's `:api`) |

## What the tool found

`wc -l` to the module-level `#[cfg(test)]`. Not measured: complexity, nesting, CRAP — this package
had no `docs/code-issues/` directory before this record, so it had never been analyzed.

Its sibling `host_relay.rs` already carries a complexity record
(`complexity-host-relay-run-host-relay-inner.md`, 263 lines / nesting 12), so the crate's two
largest files are now both on the books.

## Why it matters here

This is the in-jail runner: it holds the tool-IPC server, the relay allowlist consumption, the
egress shim, the secret-env resolution and the inner-agent spawn. It is the process every
sandboxed session's tools run inside, and it is security-relevant code — 2,611 lines is more than
a reviewer can hold while checking a confinement change.

## What would close it

Not yet designed. The plausible seams are the egress shim, the secret-env resolution and the
inner-agent spawn, each of which looks self-contained from the outside. Measure before planning:
this record exists to put the number on the table, not to prescribe a split.

**PR #545 grew it by one line of comment**, which is not the change that should pay for the
decomposition.

## Verified by hand

2026-09-26 — Confirmed the +1 is comment-only by reading the diff. Confirmed the count is to the
module-level `#[cfg(test)]`. No seam analysis performed.

2026-12-30 (#1590, `#flat-t4` 25): 2,294 -> 2,296 production lines (+2): the stderr redirect is taken from an installed port. Split deferred.
