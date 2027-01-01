# A multi-operation `move_test_binary_to_crate` apply hangs while rust-analyzer reloads

**Status:** Open
**Recorded:** 2027-01-01, PR #1664 (`#flat-t4` 64b). Related:
[anchors server stalled](2026-12-05-restructure-anchors-server-stalled.md).

Eleven test binaries, from `tddy-session-lifecycle/tests` and `tddy-daemon-rpc/tests` into wiring crates.
`check --deep` reported `no findings`. Each operation edits build files, so the daemon starts a new rust-analyzer per
operation (about 12 minutes each here), and twice it never became ready. Three of the eleven moves were applied.

```json
{"op":"move_test_binary_to_crate","group":"suites","anchor":{"kind":"symbol",
  "file":"packages/tddy-session-lifecycle/tests/staging_rpc_acceptance.rs","path":"staging_rpc_acceptance"},
 "to":"packages/tddy-session-files/whole/wiring-tests"}
```

```
indexing (+30.0s): still waiting (9m30s) — a rust-analyzer/analyzerStatus request in flight: rust-analyzer behind a
shared client is still loading; its last words, unchanged for 19m30s: "Building CrateGraph"; furthest: Roots Scanned 100%
```

The first hang read `"Loading proc-macros: .../libdarling_macro-2379647443.so"`, unchanged for 14 minutes. In the
second, `rust-analyzer` had used 36 seconds of CPU in 38 minutes with every thread waiting on a futex, and the run
did not refuse it as `ServerStalled`. Killing its proc-macro server did not free it.

Test binary moves no longer wait for a reload. What remains is the stall: another operation that follows a build
change still waits for one, and a request in flight to a frozen server is not refused. Why rust-analyzer freezes
is not known.

The remaining eight suites were moved by hand (`git mv`).
