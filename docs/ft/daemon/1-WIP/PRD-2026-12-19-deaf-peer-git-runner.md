# PRD — Daemon git network operations run off the async workers, time out and never prompt

**Date**: 2026-12-19
**PRD Type**: Bug Fix
**Streak**: `#deaf-peer` 1/5 (stack `git-runner`: n1 · n5)

## Affected features

- [livekit-peer-discovery.md](../livekit-peer-discovery.md) — a peer RPC that fetches (ResolveWorkItemBase)
- [remote-managed-worktree.md](../remote-managed-worktree.md) — `git:` section of `daemon.yaml`
- [clone-ssh-passphrase.md](../clone-ssh-passphrase.md) — a locked key is answered through the inbox, never a tty

## Summary

On 2026-12-19 a locked GitHub SSH key froze three tokio workers for 10+ hours: `git fetch` ran with
a blocking `Command::output()` directly on an async worker, ssh opened `/dev/tty` to ask for the
passphrase, and nothing bounded the wait. `ResolveWorkItemBase` timed out at every caller, and
because a tokio abort cannot land in a task stuck in a blocking syscall, the RPC participant's
peer teardown hung behind it.

## Proposed changes

- Every git operation in `tddy-git` that contacts a remote runs through **one bounded runner**:
  stdin closed, `GIT_TERMINAL_PROMPT=0`, ssh **always** in batch mode (`-o BatchMode=yes`, also on
  the ambient path that today inherits a prompting ssh), the child in **its own session with no
  controlling terminal** (`setsid`), and killed — with its process group — when it outlives the
  bound. The failure says so: `git fetch origin: no answer within 300 s — killed`.
- The bound is `daemon.yaml` `git.network_timeout_secs` (default **300**), applied once at startup
  like `git.ssh_command`.
- The chain-base resolution the daemon runs inside async handlers (`ResolveWorkItemBase`, the start
  path's local stack-parent resolution) runs on the blocking pool, never on an async worker.

**Stays the same:** key settling (#1193), the agent-side `tddy-tools git-ssh` wrapper (#1243), the
start's passphrase prompt (#1255). A locked key still fails readably and is unlocked through the
inbox flow — never a tty.

## Impact

- A hung remote costs one blocking-pool thread for at most the bound, never an async worker.
- A host whose ssh relied on prompting at a terminal now fails fast in batch mode (intended: a daemon
  has no one at its terminal; the CLI's TUI cannot host a prompt either).

## Acceptance criteria

- [ ] A fetch from a remote that never answers is killed at the bound and the error names the bound
- [ ] The remote git child has its own session (no controlling terminal)
- [ ] An ambient (unsettled) remote git runs ssh in batch mode
- [ ] `git.network_timeout_secs` is read from `daemon.yaml`; unset means 300 s
- [ ] The async chain-base resolution leaves the runtime free while its fetch waits
