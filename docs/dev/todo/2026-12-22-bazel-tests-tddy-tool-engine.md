# 2026-12-22 — Bazel: `tddy-tool-engine` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-tool-engine` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-tool-engine`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tool-engine/tests/execute_tool_acceptance.rs` | reads sibling packages |
| `packages/tddy-tool-engine/tests/shell_containment_red.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-tool-engine/tests/start_session_args_parity.rs` | reads sibling packages |
| `packages/tddy-tool-engine/tests/tool_engine_acceptance.rs` | uses excluded crate tddy-session-lifecycle |
| `packages/tddy-tool-engine/tests/work_queue_vocabulary.rs` | reads sibling packages |
| `packages/tddy-tool-engine/tests/worktree_tools_parity.rs` | reads sibling packages |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
