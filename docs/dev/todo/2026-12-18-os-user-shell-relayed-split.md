# `os_user_shell.rs` split (deferred from #1241)

**Detected:** 2026-12-18 — `/pr-wrap` step 3.5 file-length gate on #1241 (`#supervised-rpi5` 1/5), production lines counted to the first `#[cfg(test)]`
**Metrics:** **593 production lines** · budget 500 · already over at merge-base (540)
**Status:** Open — partially done 2026-12-26 by `#flat-deps` 12/15 (#1382): the relay socket moved to
`os_user_shell/relay_socket.rs`, **593 → 554 production lines**, still over budget

`packages/tddy-spawn/src/os_user_shell.rs` was already over the 500-production-line budget at the merge-base (540) and #1241 grew it to 593 (relayed `PATH`, `stderr_socket` binding, stdin half-close in `exec_relayed`/`streamed_relayed`). The split is deferred to a post-stack follow-up because dependent node `n5` (`supervised-pty-spawn`) shares the file — restructuring it inside #1241 would cascade rename fallout through the dependent diffs.

## What would close it

After the `#supervised-rpi5` stack lands, split `os_user_shell.rs` (relayed-env construction, relayed spawn/exec/streamed paths, and the local/privilege-planning paths are the natural seams) so every resulting file is under 500 production lines, with `./test -p tddy-spawn` green before and after.
