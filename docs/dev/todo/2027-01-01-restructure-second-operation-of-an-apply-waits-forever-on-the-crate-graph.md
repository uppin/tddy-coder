# `restructure apply` of a multi-operation plan hangs after its first operation

**Status:** Open
**Recorded:** 2027-01-01, PR #1670 (`#flat-t4` 67), engine built from `0dc78ec4e`

A plan of several `move_test_binary_to_crate` lines passes `check --deep` with `no findings`. `apply` writes the first
operation, then waits on the language server without end, and the other operations never run. It happened twice, the
second time after the daemon was restarted.

```jsonl
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coding-subagent/tests/headless_written_files.rs","path":"headless_written_files"},"to":"packages/tddy-coding-subagent/headless-files"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coding-subagent/tests/sweep_headless_dirs.rs","path":"sweep_headless_dirs"},"to":"packages/tddy-coding-subagent/headless-files"}
```

```text
[1/2] op 0: MoveTestBinaryToCrate -> 3 file(s) applied
indexing (+30.0s): still waiting (1m30s) — a rust-analyzer/analyzerStatus request in flight: rust-analyzer behind a
shared client is still loading; its last words, unchanged for 11m30s: "Building CrateGraph"; furthest: Roots Scanned 100%
```

The tree after the kill holds the first move complete, and `.restructure/<run>/` holds its journal.
A plan of one operation is the way around it.

One operation per plan on a fresh daemon works but costs the whole build gate each time: about 24 minutes for the first
suite of `tddy-daemon-rpc`, whose test targets the gate builds.
