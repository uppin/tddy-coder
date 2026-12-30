# Managed Codebase Workflow (workflow-aware, self-managing Claude CLI)

**Product area:** Coder
**Updated:** 2026-07-03

## Summary

A new-session **"Managed codebase"** option makes a Claude-CLI session *workflow-aware and
self-managing*. When enabled, the user picks a **workflow recipe** (`tdd`, `bugfix`, …) and,
optionally, one or more **specialized subagents**. The daemon then launches Claude so that it:

1. Receives the recipe's **orchestration system prompt** (`WorkflowRecipe::orchestration_system_prompt`),
   which describes the state machine, the `transition` tool contract, and the subagent go/no-go protocol.
2. Drives its own workflow by calling `tddy-tools transition --to <goal>`, which advances a
   **per-session** [`WorkflowController`] that validates the edge against the recipe graph and
   **persists** the new state into that session's `changeset.yaml`.

Previously these two concerns were split and neither reached a Claude-CLI session: recipe selection
was offered only for the `"tool"` session type (which spawns `tddy-coder`), and the "Managed codebase"
section on Claude-CLI sessions only attached specialized subagents (with no workflow). The agent-driven
machinery existed (`presenter/agent_session_runner.rs`, gated behind `TDDY_AGENT_DRIVEN`) but was wired
only into the in-process `tddy-coder` path. This feature exposes it to Claude-CLI sessions through an
explicit UI control, for both **sandboxed** and **non-sandboxed** sessions.

> **Terminology.** "Managed codebase" here means *workflow-managed* (Claude manages the workflow state
> machine). This is distinct from the remote managed-**filesystem** mode in
> [managed-codebase-subagents.md](managed-codebase-subagents.md), where the repo is not mounted and the
> agent reaches it only through `mcp__tddy-tools__*` exec tools. The two can co-exist on a sandboxed
> session; this document is about the workflow dimension.

## How the transition reaches the daemon

`tddy-tools transition` always runs **on the host**, so the existing `TDDY_SOCKET` relay is reused
unchanged (no `tddy-tools` change, no proto change — `StartSessionRequest.recipe` and
`.managed_codebase` already exist):

- **Sandboxed** sessions never mount the repo; the agent's `Shell` tool relays back to the daemon and
  runs `sh -c "<command>"` on the host in the worktree, so the `tddy-tools transition` child inherits
  the daemon-provided per-session env.
- **Non-sandboxed** sessions spawn the agent in a host PTY (or tmux pane) with no `TDDY_*` variable;
  a `tddy-tools` it runs from its shell resolves via `--socket`, `--session-file` (the per-session
  `bin/tddy-tools` wrapper on its `PATH` names `<session_dir>/session.json`), or session-naming
  environment variables, and its `tddy-tools --mcp` server gets it in its registration's env.

The single blocker was that the transition-handler registry (`toolcall/transition.rs`) is
process-global — unsafe for a daemon serving concurrent sessions. It is made **per-instance** on
`ToolcallRpcService`, and the daemon hosts **one toolcall listener per session** whose handler is that
session's `WorkflowController`. The listener socket path is the `TDDY_SOCKET` of the relay's
per-session env (sandboxed), and of the tool-server registration and session pointer (host,
`<session_dir>/session.json` under `<tddy_home>`).

## Architecture

```
Web CreateSessionPane (claude-cli | cursor-cli)
  [x] Managed codebase                    StartSessionRequest
      Recipe:    [ tdd ▾ ]        ──────►   recipe = "tdd"
      Subagents: [x] fastcontext           managed_codebase = true
                                           specialized_agents = ["fastcontext"]
        │
        ▼
  daemon start_session → start_cli_harness_session | start_sandboxed_cli_harness_session (managed_recipe)
        │  seed changeset.yaml state = recipe.start_goal()
        │  set_up_managed_workflow: WorkflowController + per-session toolcall listener
        │  launch claude with --append-system-prompt-file <orchestration prompt>
        │    OR cursor with .cursor/rules/tddy-managed-workflow.mdc (no --append-system-prompt-file)
        │    OR antigravity with --add-dir .tddy/agy/<session_id> (`AGENTS.md` + `.agents/mcp_config.json`)
        │  TDDY_SOCKET=<listener> → the tddy-tools MCP server env and <session_dir>/session.json
        │    (never the agent process env)
        ▼
  Agent runs → `tddy-tools transition --to <goal>` (on host, via the bin wrapper)
        │  socket from `<session_dir>/session.json` → per-session ToolcallRpcService → WorkflowController
        ▼
  WorkflowController validates edge, persists state.current → changeset.yaml
```

## User story

As a developer, I want to start a Claude-CLI or Cursor-CLI session that follows a chosen workflow (e.g. TDD) and
manages its own progress, so that the agent advances through the workflow's goals and records its state in
`changeset.yaml` — the same durable state the rest of the system reads — instead of running as an
unstructured free-form session.

## Acceptance criteria

### Web (CreateSessionPane)
1. For `session_type == "claude-cli"` **or** `"cursor-cli"`, a **"Managed codebase"** control is an explicit checkbox
   (`create-session-managed-codebase-toggle`). It is absent for the `"tool"` session type.
2. When the checkbox is enabled, the form reveals **both** a **workflow-recipe** picker
   (`create-session-recipe-select`) and the **specialized-subagents** multi-select
   (`create-session-managed-codebase-section`).
3. Submitting a managed Claude-CLI or Cursor-CLI session sends `managed_codebase = true` and the selected `recipe`
   on `StartSessionRequest`; `managed_codebase` is the explicit flag (no longer implied by the number
   of selected subagents).
4. A managed session with a recipe and **no** subagents still sends `managed_codebase = true` and the
   selected `recipe` (a case the implied model could not express).
5. When the checkbox is disabled, the request carries `managed_codebase = false` and an empty `recipe`.

### Daemon (StartSession → claude-cli | cursor-cli)
6. A managed CLI session (`managed_codebase = true`, non-empty `recipe`) seeds the session's
   `changeset.yaml` `state.current` with the recipe's start goal before launch (e.g. `interview` for
   `tdd`).
7. A managed CLI session with an **unknown** recipe is rejected with `INVALID_ARGUMENT`.
8. A managed **claude-cli** session launches `claude` with `--append-system-prompt-file` pointing at a file
   whose content equals `orchestration_system_prompt(recipe, start_goal)` (`tddy_workflow_engine::workflow::orchestration`).
   A managed **cursor-cli** session writes the same orchestration text to
   `<worktree>/.cursor/rules/tddy-managed-workflow.mdc` (Cursor has no `--append-system-prompt-file`).
9. A managed CLI session's per-session `TDDY_SOCKET` (the session's toolcall listener) reaches its
   `tddy-tools` — through the per-session `bin/tddy-tools` wrapper and the tool-server registration on the host, through
   the Shell relay's env in a jail — never the agent process's environment.
10. An **unmanaged** CLI session (`managed_codebase = false`) launches with no orchestration
    prompt and no workflow wiring (behavior unchanged from today).
11. A host-side `transition` for a managed session validates against the recipe graph and persists the
    new `state.current` to `changeset.yaml`; an illegal transition is rejected and leaves the state
    unchanged.
12. Applies to **both** sandboxed and non-sandboxed **claude-cli** and **cursor-cli** sessions. The explicit
    `managed_codebase` + `recipe` request drives it; `TDDY_AGENT_DRIVEN` remains only for the
    `tddy-coder` path and is unaffected.
12a. Any CLI agent whose spec declares the `managed_workflow` capability (`claude.yaml`,
    `cursor.yaml`, and `antigravity.yaml` among the built-ins, or a dropped-in
    `<tddyhome>/tools/<id>.yaml`) runs a managed session through the generic spec launch: the
    recipe's prompt goes through the spec's `append_system_prompt` flag or `instructions.overlay_file`
    (`<workdir>/.tddy/agy/<session_id>/AGENTS.md`), and the workflow is attached once the agent runs.
    The managed `TDDY_*` pairs (`TDDY_SOCKET`, `TDDY_SESSION_DIR`, `TDDY_REPO_DIR`) are carried by the
    agent's `tddy-tools --mcp` registration (e.g. `McpSlot::File` or `McpSlot::OverlayDir`
    `.agents/mcp_config.json` with `timeoutSeconds: -1` and `background: "always"` on
    `WaitSessionWatchEvents`, `WaitProjectNotifications`, and `WaitForTask`) and the session's
    `<session_dir>/session.json` pointer (reached through the `bin/tddy-tools` wrapper), never the agent process. A managed start of an agent without
    `managed_workflow` is rejected with `INVALID_ARGUMENT`, naming the agent. A jailed managed start
    carries its workflow through `managed_jail_env` (the Shell relay's session env) and writes no
    pointer.

### Concurrency
13. The transition handler is per-session (per-instance on `ToolcallRpcService`), so concurrent managed
    sessions never route a `transition` to another session's controller. The process-global registry
    remains as a fallback only for the in-process `tddy-coder`/`agent_session_runner` path.

## Non-goals (v1)
- Client-push streaming of workflow events for Claude-CLI managed sessions — state is persisted to
  `changeset.yaml` and reflected in `SessionMetadata.activity_status`; live event streaming to the web
  UI is a follow-up.
- `tddy-tools ask` / `approve` over the per-session toolcall listener — Claude-CLI sessions use the MCP
  `approval_prompt` tool + PTY for those; the per-session listener serves `transition` only.
- Managed workflow for the `"tool"` session type (it already has recipe selection via `tddy-coder`).
- Toggling sandbox mount behavior based on `managed_codebase` (the sandboxed path is already
  proxied-tools-only; see [managed-codebase-subagents.md](managed-codebase-subagents.md)).

## Related
- [Specialized subagents (picker)](specialized-subagents.md) — the multi-select this feature reuses.
- [Workflow recipes](workflow-recipes.md) — the recipe registry and `orchestration_system_prompt`.
- [Managed codebase (remote filesystem mode)](managed-codebase-subagents.md) — the other "managed" axis.
