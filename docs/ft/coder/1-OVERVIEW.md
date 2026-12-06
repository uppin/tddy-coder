# Coder — Product Area Overview

**Type**: Technical Product (Developer Tool)
**Status**: Active
**Updated**: 2026-11-28

## Summary

tddy-coder is a TDD-driven development CLI that orchestrates an LLM coding backend (Claude Code CLI, Claude ACP, Cursor agent, OpenAI Codex CLI, OpenAI Codex via ACP (`codex-acp`), OpenCode via ACP (`opencode`), or Stub) through a strict workflow: plan → acceptance-tests → red → green → demo → evaluate → validate → refactor → update-docs. It produces structured artifacts (PRD.md, TODO.md, acceptance-tests.md, progress.md, etc.) in a plan directory and maintains workflow state in changeset.yaml. The **`workflow`** subsection of **`changeset.yaml`** persists post-green routing, branch/worktree intent, and (**when present**) optional post-workflow GitHub PR and session-worktree elicitation fields validated by **`changeset-workflow`**; see **[post-workflow-github-pr-elicitation.md](post-workflow-github-pr-elicitation.md)**. The tool supports both TUI mode (interactive ratatui interface) and plain mode (linear output for piping and scripting).

## Target Users

- **Developers** using TDD to build features from a natural-language description
- **Teams** adopting structured planning and acceptance-test-driven workflows
- **Automation** via piping, `--prompt`, and gRPC remote control

## Core Capabilities

| Capability | Description |
|------------|--------------|
| **Planning** | Accepts feature description via stdin or `--prompt`; invokes LLM in plan mode; produces PRD.md, TODO.md, changeset.yaml |
| **Plan Approval** | After plan completes, user can View PRD, Approve (proceed), or Refine (feedback loop) |
| **Acceptance Tests** | Creates failing acceptance tests from PRD; writes acceptance-tests.md |
| **Red-Green** | Red creates skeletons and failing tests; Green implements production code to make them pass |
| **Demo** | Executes demo plan from demo-plan.md (optional, prompted after green) |
| **Evaluate** | Analyzes git changes for risks; produces evaluation-report.md |
| **Validate** | Subagent-driven validation (tests, prod-ready, clean code) |
| **Refactor** | Executes refactoring plan from validate phase |
| **Update Docs** | Reads planning artifacts and updates target repo documentation per repo guidelines |
| **TUI** | Full ratatui interface: activity log, status bar, inbox, clarification prompts, plan approval |
| **gRPC** | `--grpc` exposes bidirectional streaming for programmatic control (E2E tests, automation); `StreamTerminal` streams raw TUI bytes for remote viewing |
| **LiveKit** | `--livekit-url`, `--livekit-room`, `--livekit-identity` with either `--livekit-token` or `--livekit-api-key`/`--livekit-api-secret`. Key/secret generate tokens locally and auto-refresh before expiry. |
| **Web Bundle** | `--web-port` and `--web-bundle-path` serve pre-built tddy-web static assets over HTTP (TUI and daemon modes) |
| **Backend selection** | With `--agent` omitted, users pick the coding backend (Claude, Claude ACP, Cursor, Codex, Codex ACP, Stub) via TUI `AppMode::Select` or a plain numbered menu. With `--agent` set, selection is skipped. Per-backend default models apply; `--model` overrides. Cursor receives `--model` on `cursor agent` when configured; Codex receives `-m` on `codex exec` when configured. |
| **Workflow recipe** | **`--recipe`** selects **`TddRecipe`**, **`TddSmallRecipe`**, **`BugfixRecipe`**, **`FreePromptingRecipe`**, **`GrillMeRecipe`**, **`ReviewRecipe`**, or **`MergePrRecipe`** (**`tdd`**, **`tdd-small`**, **`bugfix`**, **`free-prompting`**, **`grill-me`**, **`review`**, **`merge-pr`**). **New sessions** with no **`--recipe`** and no **`recipe`** in **`changeset.yaml`** use **`free-prompting`**. Optional YAML **`recipe:`**; **`changeset.yaml`** stores **`recipe`** for resume. In TUI **FeatureInput**, **`/start-<recipe>`** lines switch recipe and restart the workflow; after a structured **`/start-*`** run completes, the session returns to **`free-prompting`**. |
| **Project agent skills** | Skills under **`.agents/skills/<name>/SKILL.md`** with matching frontmatter **`name`**; **`tddy_core::agent_skills`** supplies discovery, slash menu items (**`/start-…`**, **`/recipe`**, skills), and composed prompts; built-in **`/recipe`** in the presenter opens recipe selection when wired with **`with_recipe_resolver`**. Slash completion in the ratatui feature input is outside this surface. |
| **Rust code analysis** | **`tddy-tools analyze`** — llvm-cov capture, CRAP scoring, HTML report, duplicate/subset tests (`tddy-code-analysis`); skill **`analyze-code-issues`** |
| **Rust code restructuring** | **`tddy-tools restructure`** — JSONL intent plans via rust-analyzer through **`tddy-lsp`** (`tddy-code-restructuring`); skill **`code-restructuring`** |

## Backend selection at session start

- **CLI**: `--agent` is optional. Omitted → interactive choice before FeatureInput; set → that backend is used without a selection step.
- **TUI**: Synthetic clarification `Select` over backend options; `AppMode::Select` includes `initial_selected` for highlight consistency.
- **Plain**: Numbered menu on stderr; stdin line picks the backend when `--agent` is omitted.
- **Daemon / web**: `StartSession` includes `agent`; the daemon passes `--agent` into the spawned `tddy-coder`. The web Connection Screen offers backend per **new session** only (`StartSessionRequest.agent`). The choice is **per session**, not stored on the project record.
- **Models**: Defaults per backend (e.g. Cursor `composer-2.5`, Codex / Codex ACP `gpt-5`, OpenCode `fireworks/kimi-k2`); global `--model` overrides when provided.
- **Codex binary**: `--codex-cli-path` or environment variable `TDDY_CODEX_CLI` selects the `codex` executable; otherwise the `codex` name on `PATH` is used.
- **Codex ACP binary**: `--codex-acp-cli-path`, `TDDY_CODEX_ACP_CLI`, optional YAML `codex_acp_cli_path`, or `codex-acp` on `PATH` when using `--agent codex-acp`. See [codex-acp-backend.md](codex-acp-backend.md).
- **OpenCode binary**: `--opencode-cli-path`, `TDDY_OPENCODE_CLI`, optional YAML `opencode_cli_path`, or `opencode` on `PATH` when using `--agent opencode` (run as `opencode acp`). See [opencode-acp-backend.md](opencode-acp-backend.md).

## Feature Documents

| Feature | Description |
|---------|-------------|
| [Session actions](session-actions.md) | Declarative **`actions/*.yaml`** beside **`changeset.yaml`**; **`tddy-tools list-actions`** / **`invoke-action`**; JSON Schema inputs; optional cargo-style summaries; path sandbox aligned with **`repo_path`** |
| [Workflow JSON Schemas](workflow-json-schemas.md) | JSON Schema contracts per goal; `goals.json` registry; `tddy-tools` `get-schema`, `list-schemas`, `submit` validation |
| [Work item files](work-item-files.md) | Files a work-queue item carries: attach/detach/list tools and RPCs, an attachment icon on queue rows, and delivery into every session spawned for the item as start attachments |
| [Post-workflow GitHub PR and worktree elicitation](post-workflow-github-pr-elicitation.md) | Durable **`changeset.workflow`** post-workflow fields; **`persist-changeset-workflow`**; **`merge_persisted_workflow_into_context`**; **`post_workflow`** helpers for ordering, resume gating, and operator-facing PR status strings |
| [GitHub pull request tools (MCP)](github-pr-tools-mcp.md) | **`github_create_pull_request`** / **`github_update_pull_request`** on **`tddy-tools --mcp`**; shared REST constants; merge-pr and **tdd-small** prompt gating |
| [Workflow recipes](workflow-recipes.md) | Pluggable **`WorkflowRecipe`**; shipped recipes include **`TddRecipe`**, **`TddSmallRecipe`**, **`BugfixRecipe`**, **`FreePromptingRecipe`**, **`GrillMeRecipe`**, **`ReviewRecipe`**, and **`MergePrRecipe`**. **New sessions** default to **`free-prompting`** when no recipe is specified. **`recipe_resolve`** in **`tddy-workflow-recipes`**; string **`GoalId`** / states; **FeatureInput** **`/start-<recipe>`** and slash menu rows. **Bugfix** graph: **`interview` → `analyze` → `reproduce` → `end`** with relay **`.workflow/bugfix_interview_handoff.txt`**. **Grill me** **Create plan** brief: session **`artifacts/grill-me-brief.md`**; repo persistence per [AGENTS.md](../../../AGENTS.md) (**`plans/`** or a feature-doc path). |
| [Planning Step](planning-step.md) | Plan goal, acceptance-tests goal, plan approval gate, CLI interface, LLM backend abstraction |
| [Implementation Step](implementation-step.md) | Red, green, demo, evaluate goals; state machine; output artifacts |
| [gRPC Remote Control](grpc-remote-control.md) | `--grpc` flag, bidirectional streaming, programmatic control for E2E and automation |
| [TUI status bar](tui-status-bar.md) | Spinner and session segment on the status line; parity with Virtual TUI / streamed frames |
| [Feature prompt: agent skills](feature-prompt-agent-skills.md) | **`.agents/skills`** discovery, composed skill prompts, presenter **`/recipe`** selection |
| [Rust code analysis](rust-code-analysis.md) | **`tddy-tools analyze`** — CRAP, coverage, duplicate tests (Rust v1) |
| [Rust code restructuring](rust-code-restructuring.md) | **`tddy-tools restructure`** — plan-driven refactors via **`tddy-lsp`** (Rust v1); plans are loaded into a plan store, executed by reference and written back; a cross-crate move reads every path the moved file names from one path survey; a same-crate `move_item` re-points a caller's import, follows a facade path under `canonical_paths`, and carries an intra-doc link with the item; a run records every process it starts and how each ended; a wait that lasts names its stage and the server it waits on, on a fixed heartbeat, and a wait whose server has gone silent past a bound (30 s once the index is ready, 10 min of unchanged words while it loads) is refused naming the stage, with no deadline on total time; `snapshot` writes the header a plan of bare operations lacks, from the files the operations' anchors name; `retarget_impl` moves an inherent `impl`'s members to another type of the same crate, re-pointing the moved members' paths, and `verify` accounts for a declared retarget; `repoint_call` re-points one call's callee, or the receiver of every call of a method, and `verify` accounts for a declared re-point; `repoint_facade_imports` re-points a file's (or a module's) paths that go through a `pub use` of another crate to the crate that defines them, splitting a grouped `use` whose members disagree, and `check --deep` lists what it would rewrite; a same-crate move widens the private fields and `impl` methods it splits from their users, `reparent_module` widens what its moved tree reaches in the old parent and its ancestors, and `apply` removes the directories a move empties; a multi-seam plan resolves each seam against the files the earlier seams wrote, so `check --deep`, `apply --dry-run` and `apply` agree on refusals and widenings, and `check --deep` prints each widening; an extraction's `named` facade keeps every `pub` path and puts the names only tests reach under `#[cfg(test)]`, a crate move removes a `mod` declaration with its comments (which travel to the destination) and keeps `use` runs apart, a glob only tests read is gated by the tidy, and a failed compile gate says the tidy did not run; an `extract_method` keeps the comments of its range, writes signatures that pass the lint gate and name types the way the file names them, spells its return type as the caller does, and lifts a run of `return Err(..)` guards into a function called with `?`; the tidy removes an unused `mut`, and `extract_module` carries the parent's `use … as _;` imports; a cross-crate move carries a module's directory children, and the facade it leaves keeps the visibility of the `mod` line it replaces; `read_fields_through` rebinds the `self` a range of a method reads to a local inserted before it (field reads through a state value, or every `self`), so a following `extract_method` writes a free function, and `verify` accounts for a declared rebind; `detach_method` turns the members of one inherent `impl` into free functions over a named parameter and re-points every caller, and `verify` accounts for a declared detach; `retarget_impl` with `variant: "leave_delegator"` leaves a forwarding method on the old type for each moved method and notes the ones nothing calls; a cross-crate move splits a grouped `use` whose members need different qualifiers instead of refusing it, follows a path through the origin's glob facade to a co-moving member, reads `pub(in …)` as a visibility rather than an edge, and `check`'s stranded-sibling finding reads the paths `apply` refuses on; a module or cluster crate move creates its destination crate when the plan line carries `name`, and a later operation moves into it; the manifest pass copies a crate imported under its own name (`async-trait`) and one the origin declares only under a target table (`libc`); `apply` refuses a move of a file git does not track before the operation writes anything, its baseline compile gate covers the destination of every cross-crate move, each process an operation or a group starts is recorded with that operation or group, and a stale plan that a run of it wrote back is refused saying so |
| [Zed extensions](zed-extensions.md) | **`tddy-tools extensions`** — install (from Zed's registry or a dev directory), list and remove Zed extensions under `<tddy data dir>/extensions`, in Zed's installed layout; atomic install with validation of every archive entry, link and declared file |
| [Warm code-intelligence daemon](warm-code-intelligence-daemon.md) | **`tddy-index-daemon`** — one binary, two lifetimes: run one operation in process, or hold a warm rust-analyzer index per worktree and serve `code_index.CodeIndexService` over **gRPC** and **stdio**; holds loaded plans per root |
| [Activity log streaming](activity-log-streaming.md) | User **`User:`** / **`Queued:`** lines in the activity log; incremental agent tail; **`AgentOutput`** as the streaming channel for workflow chunks |
| [Codex ACP backend](codex-acp-backend.md) | **`--agent codex-acp`**: ACP to **`codex-acp`** subprocess; resume via **`load_session`**; **`codex_thread_id`** parity with **`codex`**; OAuth retry via **`codex login`** and **`codex_oauth_authorize.url`** |
| [OpenCode ACP backend](opencode-acp-backend.md) | **`--agent opencode`**: ACP to **`opencode acp`**; models from a new session; on a provider account the generated **`opencode.json`** through **`OPENCODE_CONFIG`** and the key in the child's environment |
| [Session participant RPC & metadata](session-participant-rpc.md) | The coder's LiveKit participant serves session-scoped **`ConnectionService`** (tools, control, VNC, screen-sharing) and publishes **`session`** metadata for the web sessions list; **`DeleteSession`/`SignalSession` are daemon-direct** (not served by the coder) |
| [Managed-codebase subagents](managed-codebase-subagents.md) | Discovery and specialized subagents over MCP; a subagent that edits works in its own per-conversation worktree, one commit per mutating call, handed back by **`subagent_end`**; a rewind takes the worktree back with the transcript; **`subagent_diff`** reads the diff between any two points of the conversation; **`subagent_pull`** hands a range of its commits to the caller mid-conversation, and **`subagent_end`** takes a range, skipping what was pulled; every prompt and resume first merges the caller's current files into the conversation's worktree (**`syncWorktree`**, **`worktreeSync`**), and a caller's merged changes are never counted as the subagent's work |

## Active PRDs

Requirement changes in flight, in `1-WIP/`. Each is folded into the feature documents it names when
its changeset wraps.

| PRD | Affects |
|-----|---------|
| [App debug tools](1-WIP/PRD-2026-12-06-app-debug-tools.md) | [Session tools](managed-codebase-subagents.md), [daemon settings](../daemon/daemon-settings.md), [session drawer](../web/session-drawer.md), [Tddy Desktop](../desktop/tddy-desktop-tauri.md) — gated `AppDebug*` tools reaching the operator's running dashboard (logs, mask, state, DOM, eval with in-window approval) for tddy-coder projects only |
| [App debug tools — logs and mask](1-WIP/PRD-2026-12-06-app-debug-logs.md) | `#app-debug` n2 — see the row above for the feature |
| [App debug tools — browser eval](1-WIP/PRD-2026-12-06-app-debug-eval-browser.md) | `#app-debug` n3 — see the row above for the feature |
| [App debug tools — state and DOM](1-WIP/PRD-2026-12-06-app-debug-inspect.md) | `#app-debug` n4 — see the row above for the feature |
| [App debug tools — desktop eval](1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md) | `#app-debug` n5 — see the row above for the feature |
| [Restructure refusal truth and authoring gates](1-WIP/PRD-2026-09-17-restructure-refusal-truth-and-authoring-gates.md) | [Rust code restructuring](rust-code-restructuring.md) — refusal classes, import restoration, a leftover-reference preflight, `restructure snapshot`, and the authoring gates |
| Stack tools served by the daemon | [PR stacking § PR-management tools](pr-stacking.md#pr-management-tools) — the eleven plan and read tools are daemon exec tools addressed by `queue_id`, offered by role: orchestrators all eleven, a stack's node sessions status and read for their stack |
| Stack git tools run by the daemon | [PR stacking § Merge and repoint](pr-stacking.md#merge-and-repoint) — merge, repoint, rebase and conflicts run daemon-side in each node's worktree, addressed by `queue_id`, offered to orchestrators alone |
| [Work item groups](pr-stacking.md#work-item-groups) | [PR stacking](pr-stacking.md) — a work item groups gh stacks and free PRs as member items, with a rolled-up status and `work_group_*` tools (`#pr-groups` 1/5) |
| [Work item group rows](../web/prstack-package.md) | [PR stacking § Web UI](pr-stacking.md) — the queue view shows a group as one collapsed row with its roll-up and expands it into its member PRs (`#pr-groups` 2/5) |
| [A group follows its gh stack](pr-stacking.md#work-item-groups) | [PR stacking](pr-stacking.md) — the GitHub inbox watches a grouped stack; upstream membership changes are applied to the group and announced (`#pr-groups` 4/5) |
| [A group owns one session over all its PRs](pr-stacking.md#work-item-groups) | [PR stacking](pr-stacking.md) — `work_group_spawn_session` and a worktree per member on demand (`work_group_member_worktree`); Start group session on the group row (`#pr-groups` 5/5) |

## Integration Points

- **tddy-core**: Workflow engine (`WorkflowEngine`), recipe trait (`WorkflowRecipe`), graph execution, `RunnerHooks`, `CodingBackend` trait; goals and states are string IDs, not a fixed enum
- **tddy-workflow-recipes**: `TddRecipe`, `BugfixRecipe`, and **`recipe_resolve`** (single source for CLI/daemon recipe names); graph definitions, hooks, parsers, and backend hints per recipe
- **tddy-tui**: Ratatui view layer, PresenterView implementation, key mapping
- **tddy-service**: gRPC service, proto definitions, event conversion (renamed from tddy-grpc; contains EchoServiceImpl, TerminalServiceImpl, DaemonService)
- **tddy-demo**: Same app with StubBackend for demos and E2E tests
- **tddy-livekit-rpc-web**: ConnectRPC Transport over LiveKit data channels for browser clients calling Rust RPC services
- **Headless coding agents** (`--agent claude`, `cursor`, `codex`): configured by their tool definitions, not by Rust per agent. One headless backend runs every one of them from its spec's `coding_agent.headless` section (`<tddyhome>/tools/<id>.yaml` overrides the built-in): the argv (`claude -p … --output-format stream-json`, `agent -p …`, `codex exec --json`, `oz agent run`), the stream adapter that reads its output (a spec naming an adapter this build does not register is refused at load), and the protocol fields that say how the goal's permission mode, the system prompt, the `tddy-tools` MCP server and approval tool, a provider route's model and a fresh session id reach the agent. A YAML-only agent naming a registered adapter runs a workflow turn with no code change. A spec that does not load refuses the backend; there is no hand-built fallback.
- **Any registry agent** (`--agent <id>`): `tddy-coder` builds the workflow backend of any agent the coding-agent registry holds — the built-ins, `oz` included, and an agent dropped into `<tddyhome>/tools/` — from its spec, over its `headless` or its `acp` section (headless when it declares both, unless the session asks for ACP). An agent with neither section is refused naming it, and an unknown id is refused listing the ids that can run a turn; nothing falls back to Claude. An ACP agent that does not open a session within 120 s is refused rather than waited on. A model-registry assistant may not take the name of any registry agent. `stub` stays the simulated-response backend.
- **What a headless turn guarantees**: it runs in the session's working directory, which must be a git checkout; the files it writes there (an MCP registration, the `.tddy/session.json` pointer a `tddy-tools` finds its session through) are git-excluded and removed when the turn ends. The agent's environment carries no `TDDY_*` variable (Codex's OAuth capture variable excepted). A turn runs in its own process group under a deadline (4 h by default): a cancel, Ctrl+C or the deadline kills that turn's processes and no other's. A failure reads `<agent> exited with code <n>: <detail>` and keeps the agent's stderr. See [tddy-agent-backend architecture](../../../packages/tddy-agent-backend/docs/architecture.md#backend-backend).
- **Codex ACP**: the **`codex-acp`** stdio agent over **`agent-client-protocol`** (see [codex-acp-backend.md](codex-acp-backend.md))

## Change History

See [changelog/](changelog/) for release note history.

## Appendices

Technical specifications and supporting documentation:

- **[Technology Stack](../../dev/guides/tech-stack.md)** — Core technologies, integration patterns
- **[Testing Practices](../../dev/guides/testing.md)** — Anti-patterns, unit/integration/production test guidelines
