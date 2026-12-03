# 2026-12-03 — The New-session form offers "Forward my SSH agent" for a target, and shows why a target start was refused

**Type:** Feature

Node 2 of the `#target-key` stack (PR #1103; node 1 #1102 delivered the opt-in surface, node 3
#1104 the passphrase prompt). Feature:
[`docs/ft/daemon/target-session-ssh-key.md`](../../ft/daemon/target-session-ssh-key.md) · web:
[`docs/ft/web/create-session-package.md`](../../ft/web/create-session-package.md).

- **tddy-session-create-web** — `CreateSessionForwardAgentToggle` (the checkbox
  `create-session-forward-ssh-agent` labelled "Forward my SSH agent", and while it is ticked the
  warning `create-session-forward-ssh-agent-warning`: git over SSH in this session uses this
  computer's ssh agent and stops working when this computer sleeps or disconnects) and
  `useForwardSshAgentToggle(sessionTarget)` (no control and no choice without a target; the choice
  resets to unchecked whenever the target changes, compared by value with `equals`); both exported
  from the package root. `CreateSessionPane` renders the toggle under the host field for a derived
  host only — never for an orchestrator or a project-home start. `CreateSessionFormValues` carries
  `forwardSshAgent`, and `buildStartSessionRequest` sends `forwardSshAgent: true` only together
  with `target`. A refused start's error is `rpcFailureText(err)` — no RPC code prefix — rendered
  with `role="alert"` and `whitespace-pre-line`, so a multi-line refusal reads as the daemon wrote
  it.
- **tddy-storybook** — `CreateSessionForwardAgentToggle` stories `Off` and `OnWithWarning`.

The deferred split of `useCreateSessionPaneState.tsx` (494 → 502 production lines, the forwarding
wiring) is recorded in
[`docs/dev/todo/2026-12-03-use-create-session-pane-state-crossed-500.md`](../todo/2026-12-03-use-create-session-pane-state-crossed-500.md).
