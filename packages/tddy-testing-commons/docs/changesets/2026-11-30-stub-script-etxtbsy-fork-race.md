# 2026-11-30 — A freshly written stub script stops failing `ETXTBSY` when a sibling test forks

**Type:** Fix (flaky test)

`stub_scripts::write_executable_script` (new) writes a script and marks it executable without ever
holding a write fd to it in the calling process: a short-lived `/bin/sh -c 'cat > "$1"'` child opens
the file itself and takes the body on stdin. `fork` hands a child every descriptor the forking
process has open, and a child that does not exec — a forked worker keeps running its parent's image
— holds them for its whole life, so a write fd held across a sibling test's fork made Linux answer
the exec of the script with `ETXTBSY` for as long as that child lived. Renaming a fully written
temp file into place does not close the race (the inherited fd names the inode, not the path), and
retrying the exec only hides it.

`StubAgentScript::build` and `remote_target::write_executable` go through the new writer;
`write_executable` also dropped its `ETXTBSY` retry — the race window no longer exists. The
fork-serialising mutex left this crate's `stub_scripts` unit tests: it is no longer needed, and
keeping it would mask a regression. `tests/stub_script_fork_race.rs` (Linux-only) pins the
mechanism deterministically and the contract — a built stub execs on the first try while sibling
threads fork — which failed at iteration 4 of 300 with errno 26 before the fix and passed 20
consecutive runs after it.
