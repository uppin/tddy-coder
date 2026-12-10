# `#key-unlock` 4/7 grew two files that were already over the 500-line budget

**Status:** Open
**Detected:** 2026-12-10 — `/pr-wrap` step 3.5 file-length gate on PR #1191 (`#key-unlock` 4/7,
the agent's `tddy-tools git-ssh` wrapper and the `ssh-key` toolcall verb)

The PR's green threaded the `ssh-key` verb and its handler beside the `github-token` precedent, and
both destination files were already over the 500-production-line budget with standing records:

| File | Production lines | Record |
|---|---|---|
| `packages/tddy-toolcall/src/toolcall/listener.rs` | 828 → 868 (+40: the `SshKey` dispatch arm, `handle_ssh_key`, the `ListenerHandlers.ssh_key` field and the builder) | `packages/tddy-toolcall/docs/code-issues/oversized-file-listener.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs` | 726 → 727 (+1: the relay threads the handler parameter) | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` |

## Why the split did not happen here

The operator's standing rule for this streak: **no file splits outside sweep PRs** — a file that
crosses the budget is deferred to a `docs/dev/todo` entry instead. Both files are also live seams of
the stack around them: `#key-unlock` n5 (the daemon's own git, PR #1193) dispatches on the same
listener, and the `#live-truth` follow-up owns `opencode_cli_spawn/resume.rs`'s split (claimed in
its record). A restructure here would cascade through their diffs.

## What would close it

The listener's own record carries the candidate seams (seam A alone brings it under budget). Split
both in a sweep PR once the `#key-unlock` stack has landed, re-measuring each record at that point.
