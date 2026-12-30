# oversized-file: spawn_broker.rs

**Location:** `packages/tddy-supervisor/src/spawn_broker.rs`
**Category:** oversized-file
**Detected:** 2026-10-24 — `/pr-wrap` step 3.5 file-length gate on #736 (`#start-progress` 3/8), and again on `#coagents` 2/8 (#721), production lines counted to the first `#[cfg(test)]`
**Metrics:** **524 production lines** (2026-12-30, #1596; 984 → 534 on 2026-11-10, #876) · budget 500
**Thresholds breached:** length 524 > 500
**Restructure:** blocked — the remaining code is the pre-exec syscall layer, about 630 lines, most of it defined twice (one item per `#[cfg(target_os)]` branch)
**Status:** Open — partially fixed 2026-11-10 by #876 (plans 11/12 applied; 09/10 deferred, see below); regressed 2026-11-09 (969 → 977, #836; 977 → 984, #859); partially fixed 2026-10-24 (1,595 → 968 by #721's split); unclaimed

09/10 deferred by the user, 2026-11-10 (#876 6e): Linux-only ranges the engine cannot move on macOS; follow-up on a Linux target
**Verified:** the engine refusals below were reproduced by hand on 2026-10-24; the 968 is a machine-measured line count after the rebase

## Measurement history

| Run | Production lines | Note |
|---|---:|---|
| 2026-10-24 | 1,526 → 1,549 | grown by #736: ChildEnvironment / EnvironmentBase::Inherited carrying the supervisor socket, and the strip-then-insert of TDDY_SUPERVISOR_SOCKET |
| 2026-10-24 | 1,549 → 1,595 | grown by #739: `ChildOutput` replacing `inherit_output`, the stderr pipe for `CaptureStderr` — split deferred with the developer's consent, #start-progress 6/8 |
| 2026-10-24 | 1,526 → 1,594 → 944 | #721, measured on its pre-#start-progress base: grew it by 68 (`StdioMode`, `ChildStdio`, the piped spawn) and then split it with engine `move_item`s into `spawn_broker/fork_broker.rs` (329), `child_environment.rs` (185) and `accounts.rs` (180). The rest could not move: see below |
| 2026-10-25 | 968 | #721 rebased onto master's #start-progress: the split kept, #736/#739's additions carried into the moved files (`fork_broker.rs` 372, `child_environment.rs` 196); `SUPERVISOR_SOCKET_ENV` stays here as the public path |
| 2026-11-09 | 969 → 977 | **regressed** by #836 (`#agent-tools` 28/32), measured against `origin/feature/agent-tools/acp-subagent-leftovers` at #836's wrap: the `EnvironmentBase::Exactly` variant and its docs. Not split: stack-shared — #859 and #865 above it modify this file (`/pr-wrap` step 3.5's stack-branch rule); left for the `#agent-tools` sweep node. The engine limit below still stands |
| 2026-11-09 | 977 → 984 | grown by #859 (`#agent-tools` 31/32): `USERS_FILE_ENV` (`TDDY_USERS_FILE`) and its doc beside `SUPERVISOR_SOCKET_ENV`. Not split there: #836, #857 and #865 in the same stack also modify this file, so a split mid-stack would conflict with each of them |
| 2026-11-09 | 984 → 984 | unchanged by #865 (`#agent-tools` 32/32): it touched the file (`SpawnPlan.checked`, the `CheckedExecutable` the exec gate returns, and the env-rule tests) without changing its production line count — the 977 → 984 above is #859's |
| 2026-11-10 | 984 → 534 | #876 (`#agent-tools` 33/33 sweep): plans 11 (`spawn_broker::process_syscalls`, + `join_cgroup_scope`) and 12 (`spawn_broker::spawn_plan`, + mount helpers) applied and verified; plans 09 (namespaces, ~325 lines) and 10 (resolve, ~95 lines) deferred by the user — Linux-only ranges the engine cannot move on macOS. Follow-up: `docs/dev/todo/2026-11-10-spawn-broker-linux-only-moves.md` |
| 2026-12-30 | 534 → 524 | #1596 (`#flat-t4` 30): the two handover variable names moved to `tddy-supervisor/api`. Still over budget |

## Why the engine stops here

`tddy-tools restructure` refuses to name an item that is defined once per `#[cfg(target_os)]` branch
(`plan is malformed: … names 2 items … qualify it with the trait`; a `#N` suffix is refused too), and
`anchors --at` inside that region answers "inside no item". That covers `GroupListId`, `GroupCount`,
`set_parent_death_signal`, `RESOLVE_NO_SYMLINKS` / `RESOLVE_BENEATH`, `open_directory_reference`,
`open_resolved`, the `enter_*_namespace` functions, `make_root_mount_private`, `bind_mount` and
`bring_loopback_up`.

## What would close it

Either the engine learns to address a `cfg`-duplicated item (by its `cfg` predicate), or the
platform pairs are restructured in place so each is one item with a `cfg` inside — then move the
namespace/mount/landlock syscalls into `spawn_broker/pre_exec_linux.rs` and the stubs beside them.
