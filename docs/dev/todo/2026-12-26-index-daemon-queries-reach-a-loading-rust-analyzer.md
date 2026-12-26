# 2026-12-26 — Code-navigation queries reach a rust-analyzer that is still loading

**Category:** Upstream defect (worked around in the restructure engine only)
**Source:** `#bazel-only-rust` 4/16 (PR #1404), `extract_method_guard_lift_acceptance` under Bazel

## What was seen

rust-analyzer 1.94.1 cancels what is in flight when a load ends. A type query cancelled inside a salsa cycle is then
refused with `ContentModified` for as long as that revision lasts, and its log repeats:

    WARN handle_code_action: Propagating panic for cycle head that panicked in an earlier execution in that revision

In the recorded run a `textDocument/hover` sent during the load was cancelled when cache priming ended, and every
`textDocument/codeAction` after it was refused at once, 30 times in 6 s. One run in forty of one test.

No upstream report of this sequence was found. [rust-lang/rust-analyzer issue 23347](https://github.com/rust-lang/rust-analyzer/issues/23347)
shows the same warning after a real panic. Nothing has been posted: that is the operator's call.

## What is covered, and what is not

The restructure engine asks a loading server nothing that needs types (`REQUESTS_THAT_NEED_TYPES` in
`packages/tddy-code-restructuring/src/backends/rust/readiness.rs`).

The other callers of the same warm server are not held: `tddy-index-daemon`'s navigation queries (definition,
references, hover) and symbol search, and `tddy-lsp-executor`'s tools, are sent as they are asked, loading or not.
One sent during a load can leave that server refusing a later query, the engine's included, until a file it depends on
changes or the server is restarted. None of this was reproduced through those callers.

A file another program edits while the engine has a request in flight can start a load the engine has not heard of yet;
the server cancels that request when it applies the edit, and the re-send waits.

## What would close it

A pinned rust-analyzer that does not keep a cancelled cycle's panic, or a decision that queries to a loading server
wait, or say they cannot be answered yet. `fake_lsp --poisons-a-query-asked-while-loading` drives the case.
