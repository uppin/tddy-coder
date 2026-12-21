# complexity: launch_on_target

**Location:** `packages/tddy-agent-launch/src/remote_agent_launch.rs:240` — `launch_on_target`
**Category:** complexity
**Detected:** 2026-11-18 — `/yolo-pr-stack` sweep-collect (`#coder-start`), function length by brace matching (fn line to closing brace)
**Metrics:** **43 lines** (2026-11-19; was 184) · **6 parameters** · budget 60 lines, 5 parameters — length closed, parameter count still 6 > 5. CRAP: below the report's top-50 cut-off (CRAP < 42), join rate 65.3% for the package (1340 of 2052), so the function's own coverage figure was not read
**Thresholds breached:** parameters 6 > 5 (length closed by the #coder-start sweep)
**Restructure:** a parameter bundle (`HostAgent` + `TemplateParams` + `RenderedSlots` into one input) — changes the public signature, so a feature change, not a Refactor node
**Status:** Open — partially fixed (length closed in the sweep; parameter count remains) — **unclaimed**

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-21 (#1272, `#start-tab` 2/8) | — | `launch_on_target` touched: it takes the recorded call out of the built client and settles it with two `settle_launch_call` calls (spawn failure, and after `judge_the_start`), the logic itself in the new `launch_call.rs` module. No parameter added or removed — the count this record tracks is unchanged, so the record stays open on it |
| 2026-11-21 (#965, `#session-liveness` 6/8) | 43 → 43 | re-measured — `launch_on_target` untouched; its line moved 227 → 235 by the `mod target_tab` and its re-export. The tab launch is a function of its own (`target_tab.rs`) sharing `transport_client` (extracted from `client_command`). Parameters unchanged at 6; unchanged, stays open |
| 2026-11-21 (#967, `#session-liveness` 8/8) | 43 → 44 | re-measured by brace match — the one line that builds the files' place grew the function by one line (`SessionFilesPlace::of(&remote)`), because `write_rendered_session_files` now takes a place the agent tab shares instead of the main's `RemoteLaunch`; its line moved 235 → 240 by the `mod target_agent_tab` and its re-export. Under the 60-line budget; parameters unchanged at 6; stays open |
| 2026-11-19 (remote-agent pid per session) | 60 → 43 | the pid-directory preparation moved into `clear_the_agent_pid_file` (18 lines), which now also names the session's own pid file; the spawn goes through `spawn_rendered_client_main` with the client's `TransportClient`. Parameters unchanged at 6 — the record stays open on them |
| 2026-11-19 (target host-path fix) | 60 → 60 | the session-file copy now returns the rewritten plan (`let plan = …`); its comment kept to three lines, so the length stays at the budget. Parameters unchanged at 6. `plan_the_launch`, `write_slot_files` and `write_rendered_session_files` moved to `remote_agent_launch/session_files.rs` (file 518 → 439 production lines) |
| 2026-11-18 (#947 wrap) | 59 → 60 | `pre_trust_a_claude_clone` call added before the terminal is registered; at the 60-line budget. Parameters unchanged at 6 (the clone root went on `RemoteLaunch`) |
| 2026-11-18 (sweep) | 184 → 59 | eight engine `extract_method`s: `judge_the_start`, `recorded_owner`, `client_command`, `remote_command`, `client_argv_and_env`, `plan_the_launch`, `write_slot_files`, `write_rendered_session_files`; every extracted function ≤ 33 lines. Parameters unchanged at 6 |
| 2026-11-18 | 180 → 184 | first detection as a record. 180 on `2ed59a3c7`, 184 on `6e88f90e6`: the ssh-only `SSH_AUTH_SOCK` copy became a `for name in ["SSH_AUTH_SOCK", "PATH"]` loop so a bare `coder`/`ssh` client is found on `PATH` (#942 area). One loop and its comment |

## What the tool found

One body creates the pid directory, builds the remote command, assembles the local PTY child's environment (`local_env`), launches the PTY, waits for the agent's start through `wait_for_agent_start`, records the owner, and registers the session. Not an analyzer score: a line and parameter count.

## Why it matters here

Every launch-path change on a remote target lands in this function; the stack's own `PATH` fix did. It is not tested in isolation, only through `remote_agent_launch_acceptance` and `coder_agent_launch_*`.

## What would close it

Bundle the six parameters (`agent`, `params`, `slots` describe one launch recipe; `remote`, `session` already bundle theirs) into one input type. That changes `launch_on_target`'s public signature and its callers, so it is not a restructure.

## Verified by hand

2026-11-18: counted 184 lines (163–346) and 180 on the base with the same awk-style brace match; read the diff — the stack's change is the loop and comment only.
