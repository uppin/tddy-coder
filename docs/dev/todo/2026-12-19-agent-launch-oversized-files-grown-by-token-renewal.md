# 2026-12-19 — split the three over-budget `tddy-agent-launch` files `#orch-git-ssh` 2/2 grew

**Category:** Deferred from `#orch-git-ssh` 2/2 (#1249)
**Source:** `/pr-wrap` file-length gate on #1249, range `origin/master..HEAD`, production lines counted to
the first `#[cfg(test)]` (the whole file when it has none)
**Consent:** the operator deferred the splits, 2026-12-19 — no sweep is planned

#1249 added a token-file renewal block to the start and resume paths, which grew three files that were
already over the 500-production-line budget on `origin/master`. None is decomposed in #1249; the growth
at the call sites was kept minimal.

| File | Production lines (`origin/master` → #1249) | What #1249 added | Record |
|---|---|---|---|
| `packages/tddy-agent-launch/src/opencode_cli_spawn.rs` | TBD → TBD | the renewal arm, exit-hook wrap and `keep_running` in `start_cli_harness_session` | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs` | TBD → TBD | the exit-hook wrap and `keep_running` of the re-armed renewal | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` |
| `packages/tddy-agent-launch/src/terminate_task.rs` | TBD → TBD | the `cancel_session_token_file_renewal` call in `spawn_termination` | `packages/tddy-agent-launch/docs/code-issues/oversized-file-terminate-task.md` |

**Why deferred.** Each file was over budget before the change and #1249 adds a handful of lines to a
function that already owns the surrounding launch steps; a split would bury a feature diff under a
move of hundreds of lines. No sweep is planned.

**What would close it:** the splits the three records already describe, done as their own change; this
entry is deleted with the last record.
