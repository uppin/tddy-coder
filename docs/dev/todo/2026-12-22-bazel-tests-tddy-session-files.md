# 2026-12-22 — Bazel: `tddy-session-files` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-session-files` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 1 of 2 pass as they are. cargo still runs every one of them (`./test -p tddy-session-files`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-files/tests/context_file_frames_unit.rs` | uses `tddy_livekit`, which is not on Bazel yet (`unresolved module or unlinked crate`) |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate `tddy-livekit`** — comes back by itself when `tddy-livekit` is on Bazel: the node that moves it re-enables the file (skill lesson 38). The crate's in-crate tests (`unit_tests = False`) wait for the same reason.
