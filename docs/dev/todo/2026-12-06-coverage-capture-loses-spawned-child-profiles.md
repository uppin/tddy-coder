# 2026-12-06 — Coverage capture shares one profile file between a test and the processes it spawns

**Category:** Defect
**Source:** `2026-12-05-lazy-code-index` (#1155), `/green-yolo` code-issues gate

`tddy-code-analysis`'s `capture_one_test` (`src/coverage.rs`) gives each test one fixed
`LLVM_PROFILE_FILE`, `tddy-coverage-{id}.profraw`, with no `%p`. `run_single_test`
(`src/harness_source.rs`) sets it on the harness, and every instrumented binary the test spawns inherits it, so the harness and its children
write the same file.

Two consequences, both seen on 2026-12-06:

- **A crashed capture.** `tddy-lsp`'s `client_roundtrip_test` spawns the crate's instrumented
  `fake_lsp`. The shared file came out corrupt, `llvm-profdata merge` segfaulted in
  `InstrProfSymtab::create`, and because one test's failure aborts the whole capture (see
  [2026-09-09-coverage-capture-writes-its-denominator-only-at-the-end.md](2026-09-09-coverage-capture-writes-its-denominator-only-at-the-end.md))
  `tddy-lsp` produced no report at all.
- **Understated coverage.** `tddy-index-daemon`'s entry points (`main`, `single_shot::run_once`,
  `serve::serve`) score 0% although a dozen acceptance suites run them through a spawned binary.
  Their CRAP records say so.

**Fix:** use a per-process pattern (`tddy-coverage-{id}-%p.profraw`), merge every file a test left,
and remove them all afterwards.

## Not analyzed in #1155

The gate was deferred by the developer on 2026-12-06, so that #bounds could have the build slot.
These packages, all touched by #1155, were **not analyzed**:

| Package | Why |
|---|---|
| `tddy-lsp` | the capture crashed (above) |
| `tddy-code-restructuring` | stopped at harness 21 of 100; the per-test capture of its 1,168 lib tests alone takes over an hour |
| `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon` | not started: build slot given to #bounds |

`tddy-index-daemon` was analyzed: its three findings are pre-existing and recorded in
`packages/tddy-index-daemon/docs/code-issues/`.

**To close:** fix the capture, then run `/analyze-code-issues` on the six packages and attribute any
finding on code #1155 changed (merge base `4d38462e8`) to that change.
