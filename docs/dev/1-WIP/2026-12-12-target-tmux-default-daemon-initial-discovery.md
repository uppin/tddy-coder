# Initial Discovery: Target sessions run in tmux by default (daemon)

**Changeset**: [2026-12-12-target-tmux-default-daemon.md](./2026-12-12-target-tmux-default-daemon.md)
**Date**: 2026-12-12
**Passes**: 1

## Combined Conclusions

- `StartSessionRequest.run_in_tmux` (proto field 47, plain `bool`) is opt-in today. The web toggle defaults off (`useCreateSessionPlacement`), the agent `StartSession` tool defaults off (`tddy-tool-engine`), and the daemon probes a target for tmux only when the flag is true.
- Target sessions are `StartSessionRequest.target` naming `SessionTarget::Coder` or `SessionTarget::Ssh` (`remote_agent_launch/target.rs`). Only CLI-harness starts on a target reach the tmux probe (`cli_branch_starts::start_cli_harness` → `agent_to_launch(..., req.run_in_tmux)` → `require_tmux_on_the_target`).
- A missing tmux on an opted-in target start already refuses `FAILED_PRECONDITION` naming tmux (`RemoteLaunchError::TmuxNotOnTarget`, via `tab_launch_status`). An unreachable target is `UNAVAILABLE`, never conflated with missing tmux. The tri-state liveness probe (`target_tmux_session_lives`) likewise treats a missing tmux (exit 127) as could-not-tell, never *gone*.
- Resume needs no new default: it follows the recorded `tmux_session` (`opencode_cli_spawn/resume.rs` passes `metadata.tmux_session.is_some()`), so a session started in tmux resumes in tmux, and one started without stays without.
- Caller distinction already exists for prompting: a start with `orchestrator_session_id` set was made by an agent tool; a form start never sets it (`target_start_agent::start_prompting`). This node uses that signal to error to the agent; the human prompt itself is the successor node's web surface.
- Operator decisions (2026-12-12): target sessions only; `run_in_tmux` becomes `google.protobuf.BoolValue` (unset = default, `false` = explicit off; breaking proto change approved); a human start whose target lacks tmux is prompted with a start-without-tmux fallback, an agent start errors.
- Step 2b: no claimed code issue is in this change's path. `oversized-file-remote-agent-launch.md` and `complexity-remote-agent-launch-launch-on-target.md` are open and unclaimed and touched by this change (⚠ DURING, not fixed here). `docs/dev/todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md` records 8 pre-existing macOS tmux test failures — local verification must not mistake them for this node's red tests.

## Exploration 1: How a session start chooses run_in_tmux today — 2026-12-12

**Agent**: parent Grep/Glob/Read
**Scope**: `docs/ft/daemon/terminal-sessions.md`, `packages/tddy-agent-launch`, `packages/tddy-service/proto`, `packages/tddy-tool-engine`, `packages/tddy-session-create-web`

### Sequence

1. Read `docs/ft/daemon/terminal-sessions.md` — the target tmux contract (`#target-tmux` 1/2, 2/2) and the tri-state probe.
2. Grep `run_in_tmux` in `packages/**/*.rs` — every production reader of the flag.
3. Read `packages/tddy-agent-launch/src/start_request_checks.rs`, `cli_branch_starts.rs`, `target_start_agent.rs`, `remote_agent_launch.rs`, `remote_agent_launch/target_tmux_tab.rs`, `remote_agent_launch/agent_probe.rs`, `remote_agent_launch/target.rs`.
4. Grep `run_in_tmux` in `packages/tddy-web`, `packages/tddy-session-create-web`, `packages/tddy-tool-engine` — the two callers that set it.
5. Step 2b scan: `grep -rl Claimed packages/tddy-agent-launch/docs/code-issues/`, `grep -rl -iE tmux docs/dev/todo/`, read the two remote-agent-launch code issues and the macOS tmux TODO.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `run_in_tmux` | `packages/**/*.rs` | `cli_branch_starts.rs:152,284`, `start_request_checks.rs:161`, `remote_agent_launch.rs:334`, `opencode_cli_spawn.rs`, `tddy-tool-engine/src/start_session_args.rs:67,286` |
| Grep | `run_in_tmux` | `packages/tddy-service/proto/session.proto` | field 47, plain `bool` |
| Grep | `runInTmux` | `packages/tddy-session-create-web/src` | toggle defaults `false`; `runInTmuxChoice` sends the bool |

### Inspected files

#### `packages/tddy-agent-launch/src/remote_agent_launch/agent_probe.rs`

**Why**: how a missing tmux is detected before anything is created.
**Excerpt**:

```rust
pub async fn probe_tmux_on_target(shell: &dyn RemoteShell, worktree: &Path)
    -> Result<(), RemoteLaunchError> {
    match probe_agent_on_target(shell, worktree, "tmux").await {
        Err(RemoteLaunchError::AgentNotOnTarget { .. }) => Err(RemoteLaunchError::TmuxNotOnTarget),
        answered => answered,
    }
}
```

#### `packages/tddy-agent-launch/src/target_start_agent.rs`

**Why**: where the probe is enforced for a start, and how form vs agent-tool starts are told apart.
**Excerpt**:

```rust
if in_tmux {
    require_tmux_on_the_target(&**shell).await?;
}
```

#### `packages/tddy-service/proto/session.proto`

**Why**: the field whose type the operator directed to change.
**Excerpt**:

```proto
bool run_in_tmux = 47;
```

### Findings

State A is opt-in at every layer; the daemon's refusal for a missing tmux already exists and already distinguishes missing (`FAILED_PRECONDITION`) from unreachable (`UNAVAILABLE`). The change is therefore: a tri-state field, an effective-default resolution for target starts, and caller-appropriate surfacing of the existing refusal.
