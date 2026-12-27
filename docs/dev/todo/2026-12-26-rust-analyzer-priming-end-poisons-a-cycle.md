# 2026-12-26 — rust-analyzer cannot prime its caches without risking a query it can never answer

**Category:** Upstream defect (worked around: cache priming is off)
**Source:** `#bazel-only-rust` 4/16 (PR #1404), `extract_method_guard_lift_acceptance` under Bazel

## What is worked around

`rust_analyzer_settings` in `packages/tddy-lsp/src/allowlist.rs` sends `cachePriming.enable = false` to every
rust-analyzer this workspace starts. Turn it back on once a pinned rust-analyzer passes the replay below.

## The report, ready to file (nothing has been posted: that is the operator's call)

**Title:** A query cancelled by the garbage collection after cache priming stays refused with ContentModified

**Version:** rust-analyzer 1.94.1 (salsa 0.25.2), Linux x86_64.

**What happens:** `textDocument/codeAction` answers `-32801 content modified` at once, every time, on a server that is
loaded and idle, until a file changes. The log repeats:

    WARN handle_code_action: Propagating panic for cycle head that panicked in an earlier execution in that revision

**Steps:** a one-crate workspace whose `lib.rs` has `pub type Res<T> = std::result::Result<T, String>;` and a function
with a `match` arm that returns early twice. Initialize without `textDocument.diagnostic`, so that the server publishes
diagnostics; `didOpen`; wait for `experimental/serverStatus` with `quiescent: true`; ask for `refactor.extract` code
actions on the arm's body.

**Rate, measured:** 7 of 303 sessions on a loaded 16-CPU host; none of 302 with `cachePriming.enable: false`.

**Reading of the source (inferred, not observed):** `PrimeCachesProgress::End` calls `trigger_garbage_collection`,
whose `trigger_lru_eviction` cancels every running query without starting a revision. What is running then is the
server's own diagnostics of the open document, or a client's query. Salsa 0.25.2 (`function/execute.rs`) throws on every
later fetch, in the same revision, of a cycle head left with no value.

**Related:** [rust-lang/rust-analyzer issue 23347](https://github.com/rust-lang/rust-analyzer/issues/23347) shows the
same warning after a real panic.
