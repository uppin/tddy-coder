# 2026-12-22 — Bazel: `tddy-host-roster` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-host-roster` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 0 of 1 pass as they are. The file's 7 other tests pass; cargo still runs every one of them (`./test -p tddy-host-roster`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs` | `send_prints_the_desktop_answer_and_appends_the_message_event_to_the_hook_log`: the answer is not one JSON line (`expected `,` or `}``, column 111); it fails through `bazel run` of the target too, so not the test sandbox |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **`send` answer** — run `bazel run //packages/tddy-host-roster:test-host_launch_tools_shim_acceptance -- --nocapture send_prints_the_desktop_answer` with the answer line printed (the assertion does not print it) and see what the shim writes to stdout besides the JSON; I did not find the cause. `host_launch_delivery_acceptance` in `tddy-agent-launch` fails the same way and shares it.
