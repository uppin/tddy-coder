# 2026-12-26 — restructure: the `ContentModified` retries are a six-second bound on a starved server

**Category:** Future enhancement (engine robustness)
**Source:** `#bazel-only-rust` 4/16 (PR #1404), first run of the live suites under Bazel

## What was seen

`RustBackend::request_settled` (`packages/tddy-code-restructuring/src/backends/rust.rs`) re-sends a request that
rust-analyzer answered with `ContentModified` 30 times, 200 ms apart (`CONTENT_MODIFIED_RETRIES`, `SETTLE_POLL`), and
then refuses with `ServerNotSettled`. That is a wall-clock bound of about 6 s, inside an engine that otherwise waits
until its caller stops waiting.

One run of `extract_method_guard_lift_acceptance::a_range_that_is_a_tail_match_arms_body_is_extracted_with_its_returns_verbatim`
failed on it:

    rust-analyzer would not settle enough to answer textDocument/codeAction after 6s (last progress: Indexing (100%))

The host's load average was 39 to 55 on 16 CPUs, and the suite was running its ten tests on parallel threads, so
sibling tests' `cargo` runs competed with the server. The index was complete and the server was answering: it was
short of CPU, not hung. The suites now run one test at a time, as under nextest, and the failure did not recur in
three runs of the suite (load 29 to 37).

## Why it was deferred

#1404 gives the suites a rust-analyzer under Bazel. It does not change the engine, and the same bound applies to a
user on a busy machine however the engine was built.

## What would close it

Decide what bounds a `ContentModified` answer: the caller's cancellation, as for indexing, or a count of re-sends
with no progress from the server in between. A test drives it with `fake_lsp` answering `ContentModified` for longer
than six seconds and then answering.
