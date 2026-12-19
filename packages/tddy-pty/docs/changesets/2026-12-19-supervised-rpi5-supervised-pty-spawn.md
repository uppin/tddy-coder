# 2026-12-19 — Adopted PTY masters (`AdoptedPtyMaster` + `adopt_with_exit_hook`)
**Type:** Feature

`tddy-pty` adopts an already-spawned PTY master instead of only opening its own pairs. `adopted.rs` wraps an `OwnedFd` in `AdoptedPtyMaster`, implementing `portable_pty::MasterPty` (`TIOCSWINSZ` resize, `TIOCGWINSZ` size, reader/writer cloning over the adopted fd), and `PtyRuntime::adopt_with_exit_hook` registers the adopted task in `TaskRegistry` and `PtyRegistry`, pumping stdin/stdout and running the exit hook exactly like a locally spawned PTY. The crate stays transport-agnostic: it never names the supervisor or the spawn broker.

Scoped suite `./test -p tddy-pty`: 19 passed, 0 failed (lib unit tests plus `tests/adopted_pty.rs`). Measurement note: `src/runtime.rs` grew 529 → 683 production lines with the adoption plumbing; the split stays deferred per [the open record](../code-issues/oversized-file-runtime.md).
