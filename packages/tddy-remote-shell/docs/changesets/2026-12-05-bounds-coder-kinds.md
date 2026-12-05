# 2026-12-05 — A stopped Coder workspace is named as stopped, and followers stop hammering it

**Type:** Fix

`RemoteShellError::Unreachable` carries a `kind` (`UnreachableKind`), classified from the
`coder` CLI's words in `src/coder/unreachable.rs` (`classify_coder_failure`); `CoderShell`
classifies in `output_of`, the ssh transport reports `Transport` for every failure. Final
measurement: `src/coder.rs` is 549 production lines (546 before this PR) — over the 500 budget,
not split here: Deferred to the #bounds sweep node (operator 2026-12-05); see
`docs/code-issues/oversized-file-coder.md`. (tddy-remote-shell)
