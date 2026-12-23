# 2026-12-23 — wasmtime without Mach ports; the target shim without GNU `date`

**Type:** Fix
**Packages:** `tddy-zed-extensions`, `tddy-host-roster`
**Found by:** `#bazel-rust-2` 20/20 (the stress run of a Bazel migration node); split out so it lands without waiting for that stack.

## wasmtime (`tddy-zed-extensions`)

- `src/wasm_config.rs` — `engine_config()`, the one `wasmtime::Config` both engines (`grammar.rs`, `wasm/host.rs`) are built from, with `macos_use_mach_ports(false)`.
  wasmtime keeps one trap handler per process and asserts that all engines agree on this option, so there is exactly one place that sets it.
- Cause: wasmtime 36's Mach-port exception thread receives with `MACH_RCV_INTERRUPT` and treats any non-success (`MACH_RCV_INTERRUPTED`, `268451845`) as fatal (`abort()`).
  A process-directed signal with a handler goes to the main thread unless it is already inside that handler, then to the next thread, which is that one. Observed as a 1-in-20 abort of
  `language_server_acceptance` under load (macOS crash report: abort in `machports::handler_thread`; the thread's own `eprintln!` is lost to libtest's inherited output capture unless `--nocapture`).
- `tests/wasm_engine_signals.rs` (macOS only) holds a `GrammarStore`, installs a slow SIGUSR1 handler, blocks SIGUSR1 on the test thread and sends 3000 signals: abort before the change, pass after.

## Shim (`tddy-host-roster`)

- `shim_script.sh` computed `sent_at_unix_ms` with `date +%s%3N`; any `date` but GNU's prints `%3N` literally, so the answer was invalid JSON. It is `$(( $(date +%s) * 1000 ))` now.
- Guard test `send_needs_no_gnu_date_to_print_one_json_answer` puts a POSIX-only `date` first on `PATH` (fails under nix too, which provides GNU `date`).
- **Receivers checked** (`sent_at_unix_ms` / `at_unix_ms`): the hook-log line the shim writes carries no timestamp; the daemon stamps `now_unix_ms()` on receipt
  (`tddy-daemon-rpc` `exec_tool/session_messages.rs`), `tddy-agent-launch` `target_messages.rs` and `tddy-session-activity` read that stamp, and messages are matched by `message_id`.
  The shim's value is only in its stdout answer, so whole-second resolution orders and dedups nothing; the field stays, as the Desktop contract has it.

## Checks

Scoped to the two packages; CI is the whole-workspace proof.
