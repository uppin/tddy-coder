# 2026-12-19 — tddy unlocks a target's locked SSH key inside the start (n125, PR #1255)

**Type:** Bug fix · **Packages:** `tddy-service`, `tddy-ssh-key`, `tddy-host-service`,
`tddy-agent-launch`, `tddy-session-files`, `tddy-tool-engine`, `tddy-session-create-web`

An orchestrated start on the Coder workspace `remote-big` (2026-12-18, investigation n124) hung ten
minutes and failed `did not finish within 600s; no step was running`: its target's git key was
locked, and the passphrase prompt it raised waited exactly the start deadline, was recorded nowhere,
belonged to no session and ignored the start's cancel. Every refusal told the operator to run
`ssh-add` by hand.

- **The wait is a start step.** `StartPhase.Step.STEP_KEY_UNLOCK` (7) and `StartPhase.detail` (3);
  `AttachmentProgressSink::begin_phase_about`; the start ledger's `StartStep.detail`; the deadline
  message names the step and its detail; the New-session form lists "Unlocking SSH key" with it.
- **Bounded and cancellable.** `tddy-agent-launch::start_key_unlock::StartKeyAsker` wraps the
  askpass endpoint for a start: logs the prompt, bounds it to `PromptWait::Within` 30 s
  (`KEY_PROMPT_MARGIN`) before the start's deadline, races it against the start's cancel.
  `StartBounds { cancel, expires_at }` threads both from `start_here` to `start_cli_harness`, whose
  two key settles moved into `settle_the_start_connection_key` / `settle_the_start_git_key`.
- **Withdrawn when abandoned.** `HostPromptRegistry::withdraw`; the askpass endpoint withdraws a
  prompt whose ask was dropped mid-wait (resolved `Cancelled`, late answer `UnknownPrompt`).
- **Asked where its owner looks.** A start's prompt context carries `orchestrator_session_id`, so an
  agent tool's start reaches the orchestrator's inbox and Desktop.
- **tddy starts the target's agent.** `tddy-ssh-key::target_git_key::start_the_target_agent`
  (`ssh-agent -s -a ~/.ssh/agent.sock`, pid in `~/.ssh/tddy-agent.pid`) when an asking settle finds
  a locked key and no agent on the target; failing fast starts nothing.
- **No refusal suggests `ssh-add`.** Every `KeyRefusal` names the key and offers only start again
  and answer tddy's prompt, give the key no passphrase, or Forward my SSH agent.

Deferred: a dashboard dialog already open for a withdrawn prompt stays until the prompt's own expiry
(`docs/dev/todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md`); resumes keep
their current prompting.

Code issues re-measured at wrap: `complexity-cli-branch-starts-start-cli-harness-from-request`
(untouched function; `cli_branch_starts.rs` 453 → 411 production lines, `start_cli_harness` shrank
by its two settles) and `complexity-svc-start-session-core-start-session-core` (unchanged: one
argument added to its dispatch line) — both stay open.
