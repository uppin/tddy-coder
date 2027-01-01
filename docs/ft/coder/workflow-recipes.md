# Workflow recipes (pluggable workflows)

**Product area:** Coder  
**Updated:** 2026-05-03

## Summary

Workflow behavior is defined by **recipes** in the **`tddy-workflow-recipes`** crate. **`tddy-core`** implements a recipe-agnostic engine (`WorkflowRecipe`, `WorkflowEngine`, graph execution, `CodingBackend`). Goals, states, transitions, hooks, backend hints, and permissions are **recipe-provided strings and metadata**, not a fixed enum in core.

The shipped recipes are **`TddRecipe`**, **`TddSmallRecipe`**, **`BugfixRecipe`**, **`FreePromptingRecipe`**, **`GrillMeRecipe`**, **`ReviewRecipe`**, and **`MergePrRecipe`**. **New sessions** with no explicit recipe use **`FreePromptingRecipe`** (`free-prompting`) by default; users can select **`tdd`** or other recipes per session or via **`--recipe`**. Recipe selection uses a single resolution path in **`tddy-workflow-recipes::recipe_resolve`**: `workflow_recipe_and_manifest_from_cli_name` and `resolve_workflow_recipe_from_cli_name` return the active `WorkflowRecipe` (and, where needed, the paired **`SessionArtifactManifest`** on the same concrete type).

## Selecting a recipe

| Surface | Mechanism |
|---------|-----------|
| **tddy-coder** | `--recipe tdd`, `--recipe tdd-small`, `--recipe bugfix`, `--recipe free-prompting`, `--recipe grill-me`, `--recipe review`, or `--recipe merge-pr`; optional YAML `recipe:` (CLI overrides). |
| **changeset.yaml** | Optional `recipe:` records the workflow for resume and session lists; empty or absent values on **new** sessions resolve to **`free-prompting`** (same as omitting **`--recipe`**). Legacy changesets without `recipe:` may still resume with resolver defaults. Initial session creation persists **`recipe`** on the written **`changeset.yaml`** so resume and tooling read the same recipe name as **`StartSession`**. |
| **tddy-daemon** | Spawns **`tddy-coder`** with `--recipe` when set; **`ConnectionService` `StartSessionRequest`** and **`TddyRemote` `StartSession`** carry a **`recipe`** string. |
| **tddy-web** | **ConnectionScreen** exposes a **Workflow recipe** control per **Start New Session**; the value is sent on **`StartSession`**. |

Allowed names are **`tdd`**, **`tdd-small`**, **`bugfix`**, **`free-prompting`**, **`grill-me`**, **`review`** and **`merge-pr`** (aligned with **`WorkflowRecipe::name()`**). No recipe plans or drives a PR stack — see [PR stacking](pr-stacking.md); a session recorded with the retired `pr-stack`, `plan-pr-stack` or `orchestrate-pr-stack` recipe is refused on resume with the recipe named. Invalid names fail on the CLI with a clear error; daemon streams report failure via **`WorkflowComplete`** with a descriptive message that lists supported names.

## Feature prompt: `/start-<recipe>`

In **tddy-coder** TUI **FeatureInput**, a submitted line that matches **`/start-<cli>`** for a supported recipe CLI name selects that recipe for the session, persists **`recipe`** on **`changeset.yaml`**, and restarts the workflow. Text after the command becomes the feature remainder for the run.

The feature-prompt slash menu lists **`/start-…`** rows for each shipped recipe before the built-in **`/recipe`** entry and project skills. Choosing a row inserts the corresponding **`/start-…`** literal for submission.

When the workflow completes successfully after a **`/start-*`** session that targeted a structured recipe (any active recipe whose name is not **`free-prompting`**), the session’s active recipe returns to **`free-prompting`** and **`changeset.yaml`** records **`free-prompting`** when the resolver succeeds.

## TddRecipe

- **Start goal:** **`interview`** (upfront elicitation before structured planning).
- **Pipeline (minimal graph):** **`interview` → `plan` → acceptance-tests → red → green → end**. **Full graph:** **`interview` → `plan` → acceptance-tests → red → green →** (optional **`demo`**) **→ evaluate → validate → refactor → update-docs → end**.
- **Handoff:** Interview output is written to **`.workflow/tdd_interview_handoff.txt`** under the session directory; **`before_plan`** loads it into context as **`answers`** so **`PlanTask`** can build a follow-up prompt (same relay idea as grill-me’s persisted answers). Demo participation and options belong in **`changeset.yaml`** under **`workflow`** (see **Changeset workflow block** in **TDD (`tdd`)** under **Developer reference (shipped recipes)** below).
- **Unanswered elicitation recovery:** When the model asks clarification in prose only (for example numbered markdown lists) and **`InvokeResponse.questions`** is empty, **`tddy_core::workflow::interview_recovery`** applies deterministic rules; **`TddRecipe::host_clarification_gate_after_no_submit_turn`** surfaces a single consolidated **`tddy-tools ask`**-shaped **`ClarificationQuestion`** batch via **`BackendInvokeTask`** (**`WaitForInput`**, **`pending_questions`**). The graph remains on **`interview`** until the user answers. Helpers **`merge_interview_recovery_answers_into_handoff`** and **`persist_interview_recovery_workflow_fields`** merge text into the handoff relay and reconcile **`changeset.yaml`** **`workflow`** fields (**`run_optional_step_x`**, **`demo_options`**, **`tool_schema_id`**). Context key **`interview_recovery_ask_count`** records **`0`** after a clean interview completion (no recovery round) for observability.
- **Structured submit:** **`WorkflowRecipe::goal_requires_tddy_tools_submit`** is **`false`** for **`interview`** (elicitation turns complete without **`tddy-tools submit`**); **`plan`** and later structured goals keep the submit contract.
- **Plan refinement (PRD feedback):** **`WorkflowRecipe::plan_refinement_goal()`** selects the planning goal for refinement flows. For **`TddRecipe`** the value is **`plan`** (not **`interview`**). **`GrillMeRecipe`** uses **`create-plan`** (not **`grill`**). Recipes without a separate elicitation step inherit the default (**`start_goal()`**).
- **Primary session document:** **`prd`** → **`PRD.md`** under the session artifact layout (see **`SessionArtifactManifest`**).
- **Session document approval:** Hook-driven **`ElicitationEvent::DocumentApproval`** after the plan task when **`WorkflowRecipe::uses_primary_session_document`** is **`true`** and the primary document is readable; the presenter and plain CLI use the same recipe-driven gate.

## TddSmallRecipe

- **CLI / recipe name:** **`tdd-small`** (**`WorkflowRecipe::name()`**).
- **Start goal:** **`plan`**.
- **Pipeline:** **`plan` → `red` → `green` → `post-green-review` → `refactor` → `update-docs` → `end`**. There are no separate graph nodes for **`acceptance-tests`**, **`demo`**, **`evaluate-changes`**, or **`validate`**; the **`red`** step uses merged red/evaluate-style prompt text, and **`post-green-review`** is a single structured submit that covers evaluate- and validate-style reporting (see **`tddy-tools get-schema post-green-review`**).
- **Primary session document:** **`prd`** → **`PRD.md`** (same manifest pattern as full TDD); **`TddSmallRecipe::uses_primary_session_document`** is **`true`** so the plan approval gate applies after **`plan`**.
- **Structured submit:** Goals follow the same JSON Schema registry as full TDD where applicable; **`post-green-review`** has a dedicated schema and parser (**`parse_post_green_review_response`**) in **`tddy-workflow-recipes`**.
- **Merged red prompt:** The **`red`** system prompt includes a **GitHub PR tools** subsection when **`GITHUB_TOKEN`** or **`GH_TOKEN`** is set (non-empty), matching merge-pr hook gating for GitHub-aware guidance. See [GitHub pull request tools (tddy-tools MCP)](github-pr-tools-mcp.md).

## BugfixRecipe

- **Start goal:** **`interview`** (shared graph task id with **TDD** where safe for backend/stub behavior).
- **Plan refinement:** **`plan_refinement_goal()`** returns **`analyze`** (not **`interview`**) so primary document review targets triage, mirroring **TDD**’s **`plan`** override after **`interview`**.
- **Initial workflow state string:** **`Interview`** (resume semantics aligned with **`TddRecipe`**).
- **Pipeline:** **`interview` → `analyze` → `reproduce` → `end`**. **`interview`** elicits bug clarification via **`tddy-tools ask`** (socket **`TDDY_SOCKET`**); persists relay text under **`.workflow/bugfix_interview_handoff.txt`** and sets **`changeset.yaml`** workflow states **`Interviewing`** / **`Interviewed`**. **`analyze`** merges that relay into the **`prompt`** before the triage system prompt, then uses structured **`tddy-tools submit`** (JSON Schema **`analyze`**) for branch/worktree/summary. **`reproduce`** does not require structured submit by default.
- **Workflow fields (interview):** Prompts require persisting **`run_optional_step_x`**, **`demo_options`**, and **`tool_schema_id`** (when applicable) into **`changeset.yaml`** under **`workflow`** via **`tddy-tools persist-changeset-workflow`** so **`merge_persisted_workflow_into_context`** matches operator intent for optional post-fix **demo** routing.
- **Host recovery:** When the model emits numbered markdown clarification without **`tddy-tools ask`**, **`BugfixRecipe::host_clarification_gate_after_no_submit_turn`** can return a consolidated **`ClarificationQuestion`** batch (**`WaitForInput`**) after **`output`** is staged on **`Context`**, analogous to **TDD** interview recovery (bugfix-specific helper in **`bugfix::interview`**). The probe requires **question-shaped** numbered lines (each numbered segment contains **`?`**) so plain numbered how-to steps do not trigger recovery.
- **Recovery persistence:** Operator answers from a recovery batch follow the **`interview`** prompt contract (**`tddy-tools ask`**, **`persist-changeset-workflow`** for **`changeset.yaml`** **`workflow`** fields). **TDD**-scoped **`merge_interview_recovery_answers_into_handoff`** / **`persist_interview_recovery_workflow_fields`** apply to **`TddRecipe`** interview recovery, not to this bugfix gate.
- **Legacy resume:** **`changeset.yaml`** states **`Init`** (and other unrecognized non-terminal strings) resolve to **`interview`** in **`next_goal_for_state`** so pre-interview bugfix sessions enter the graph at **`interview`**; operators who need to skip straight to **`analyze`** advance or edit persisted **`workflow.state`**, or start a fresh session.
- **Primary session document:** The manifest registers **`fix_plan` → `fix-plan.md`** for tooling and prompts; **`BugfixRecipe::uses_primary_session_document`** is **`false`**, so the hook-driven PRD-style primary-document approval gate does not run for this recipe.
- **Product alignment:** Interview narrows ambiguous bug reports; **analyze**/**reproduce** keep naming discipline and reproduction-first verification.

## FreePromptingRecipe

- **CLI / recipe name:** **`free-prompting`** (**`WorkflowRecipe::name()`**).
- **Start goal:** **`prompting`**; **initial workflow state string:** **`Prompting`**.
- **Pipeline:** A single graph node (**`prompting`**) implemented with **`BackendInvokeTask`**: each turn invokes the active **`CodingBackend`** (stub, Cursor, Claude, …). There is no separate **`EndTask`** edge; after a successful turn the engine pauses for the next user line (**`FlowRunner`** treats **`Continue`** with no successor task like **`WaitingForInput`** so the session stays on **`prompting`**). No multi-goal TDD pipeline unless the recipe is extended later.
- **Structured submit:** **`WorkflowRecipe::goal_requires_tddy_tools_submit`** defaults to **`true`** for TDD-style goals; **`FreePromptingRecipe`** returns **`false`** for **`prompting`** so a turn can complete from normal agent output without **`tddy-tools submit`** (open-ended chat with backends that do not relay the tool). On this no-submit path, **`BackendInvokeTask`** persists the response into **`context["output"]`** (same as the submit-success path) so downstream consumers — including the plain CLI, below — have something to read after the engine call returns.
- **Plain-mode completion (single-shot, non-interactive CLI):** **`tddy-coder`**'s plain-mode entry points (**`run_full_workflow_plain`**, **`run_goal_plain`**) distinguish a genuine clarification pause from **`FreePromptingRecipe`**'s "**`Continue`** with no successor" pause by checking whether **`context["pending_questions"]`** is present and non-empty. When it isn't (the common case for a single **`prompting`** turn with a backend like **`stub`** or **`fastcontext`** that never asks a question), the plain CLI treats the turn as complete: it prints **`context["output"]`** via the recipe's **`plain_goal_cli_output`** and exits **`0`**, instead of erroring with `no pending questions`. This makes a single, non-interactive **`free-prompting`** turn (e.g. `tddy-coder --agent fastcontext --recipe free-prompting --prompt "..."`, piped or scripted) usable outside the TUI; continuing the conversation from the plain CLI across multiple turns is not supported — that remains a TUI/web (presenter-driven) capability.
- **Prompts sent during a turn:** The agent's text is on screen before its turn ends, so a prompt can arrive while the turn is still running. It joins the inbox, and when the turn ends the oldest queued prompt starts the next turn, with the same **`[QUEUED]`** instruction prefix a completed workflow's queue uses. One prompt is delivered per turn, in the order they were sent. A clarification question with options is never answered from the inbox.
- **Activity pane:** **`FreePromptingWorkflowHooks::agent_output_sink`** forwards streaming assistant text to **`WorkflowEvent::AgentOutput`**, same pattern as **`TddWorkflowHooks`**, so the TUI activity log shows assistant output during the run.
- **Primary session document:** None in the manifest sense used for PRD-style approval; **`FreePromptingRecipe::uses_primary_session_document`** is **`false`**, so the primary-document approval gate for plan/fix-plan style review does not apply for this recipe.
- **Policy helpers:** **`tddy_workflow_recipes::approval_policy`** exposes **`supported_workflow_recipe_cli_names`** and **`recipe_should_skip_session_document_approval`** for tests and tooling that document which CLI names participate in resolver errors and which recipes skip session-document approval in policy tables.

## GrillMeRecipe

- **CLI / recipe name:** **`grill-me`** (**`WorkflowRecipe::name()`**).
- **Goals:** **`grill`** (clarify) then **`create-plan`** (write brief). **Start goal:** **`grill`**; **initial workflow state string:** **`Grill`**.
- **Pipeline:** **`grill` → `create-plan` → `end`**. **Grill** uses **`BackendInvokeTask`**. The **Grill** system prompt instructs the agent to submit clarification through **`tddy-tools ask`** (JSON payload; **`TDDY_SOCKET`** relay → presenter / TUI). Backends that emit AskQuestion-style **stream** events can still populate **`InvokeResponse.questions`** → **`WaitForInput`** (multi-turn); when a turn returns **no questions**, the task **`Continue`s** to **`create-plan`**. **Create plan** invokes the backend with a system prompt that requires **`artifacts/grill-me-brief.md`**; hooks inject **Grill** vs **Create plan** system prompts and forward **`answers` → `prompt`**; for **Create plan**, the user message is assembled from **`feature_input`**, prior **`output`**, and **`answers`** so Q&A is visible to the model.
- **Structured submit:** **`false`** for **`grill`** and **`create-plan`** (same pattern as **free-prompting**: turns complete without **`tddy-tools submit`**).
- **Session directory:** **`goal_requires_session_dir`** is **`true`** for **`grill`** and **`create-plan`**.
- **Artifacts:** **`grill_brief` → `grill-me-brief.md`** in **`SessionArtifactManifest`** (written in **Create plan** under the session **`artifacts/`** tree; not used for PRD-style approval in v1).
- **Repo persistence:** For the **working copy**, persist the same brief content under a repo path per **[AGENTS.md](../../../AGENTS.md)** (**Documentation Hierarchy** → **`plans/`**): use a path specified in **`docs/ft/`** for the feature when present; otherwise **`plans/<SOME-PLAN-NAME>.md`** at the repository root (descriptive basename, e.g. **`<feature-slug>-grill-me-brief.md`**).
- **Primary session document:** **`GrillMeRecipe::uses_primary_session_document`** is **`false`**; policy skips session-document approval alongside **free-prompting**.

## ReviewRecipe

- **CLI / recipe name:** **`review`** (**`WorkflowRecipe::name()`**).
- **Start goal:** **`inspect`** — read-only branch scope with elicitation; **initial workflow state string:** **`Inspect`**.
- **Pipeline:** **`inspect` → `branch-review` → `end`**. **`inspect`** completes without structured **`tddy-tools submit`** (**`goal_requires_tddy_tools_submit`** **`false`**). **`branch-review`** requires a validated **`tddy-tools submit --goal branch-review`** payload (JSON Schema **`branch-review`** in **`goals.json`**). The session directory stores **`review.md`** (manifest maps artifact key **`review`** → basename **`review.md`**).
- **Git context:** **`ReviewWorkflowHooks`** prepend deterministic merge-base resolution and bounded **`git diff --stat` / `git diff`** text to the system prompt for **`inspect`** and **`branch-review`**. Merge-base candidates follow a fixed order: **`origin/HEAD`**, **`origin/main`**, **`origin/master`**, **`main`**, **`master`**, then **`git rev-parse HEAD`** when no shared base exists; diff scope is **`git diff <merge_base>..HEAD`** from the resolved repository root (**`worktree_dir`** / **`output_dir`** / **`session_dir`** walk-up to **`.git`**).
- **Structured submit:** **`branch-review`** only. **`tddy-tools`** validates JSON, then relays it to **`tddy-coder`** over the session's toolcall socket (found through **`--socket`**, the **`.tddy/session.json`** pointer, then **`TDDY_SOCKET`** — see [session resolution](../../../packages/tddy-tools/docs/session-resolution.md)); with no session it fails and writes nothing. **`persist_review_md_to_session_dir`** renders **`review.md`** from the payload.
- **Primary session document:** **`uses_primary_session_document`** **`false`**. **`approval_policy::recipe_should_skip_session_document_approval`** includes **`review`** with **free-prompting** and **grill-me**.
- **Plan refinement:** **`plan_refinement_goal()`** returns **`branch-review`** so refinement targets the structured review step.

## MergePrRecipe

- **CLI / recipe name:** **`merge-pr`** (**`WorkflowRecipe::name()`**).
- **Start goal:** **`analyze`** — read-only feasibility check: fetch from origin, diff against the integration branch, report whether the merge is clean or has conflicts; **initial workflow state string:** **`Analyze`**.
- **Pipeline:** **`analyze` → `sync-main` → `finalize` → `end`**.
  - **`analyze`** — read-only, `PermissionHint::ReadOnly`, `evaluate_allowlist`. Fetches origin, examines the diff between the feature branch and the integration branch (e.g. `origin/main`), and reports: (1) whether a merge is needed, (2) whether it would be clean or has conflicts, (3) conflicting files and nature of conflicts, (4) recommendation (automatic vs manual resolution). No worktree created; runs from `output_dir`.
  - **`sync-main`** — creates/selects a session worktree via `ensure_worktree_for_session`, then invokes the agent for the actual git merge and conflict resolution (`PermissionHint::AcceptEdits`).
  - **`finalize`** — requires a validated **`tddy-tools submit --goal merge-pr-report`** payload (JSON Schema **`merge-pr-report`** in **`goals.json`**) with outcome metadata: sync strategy, PR number, merge commit SHA or skip reason.
- **Worktree:** **`MergePrWorkflowHooks::before_task`** calls **`ensure_worktree_for_session`** before **`sync-main`** (not before **`analyze`**) so the read-only analysis runs without worktree overhead. Worktree is created/selected if already available for the session.
- **Git context:** For all tasks, hooks resolve the repository root from **`worktree_dir`** / **`output_dir`** / **`session_dir`**, compute merge-base, and inject bounded **`git diff`** context into the system prompt (same approach as **`ReviewWorkflowHooks`**).
- **GitHub merge (when available):** If **`GITHUB_TOKEN`** or **`GH_TOKEN`** is set, the **`finalize`** step can locate the open PR for the current branch and merge it via the GitHub REST API (`PUT /repos/{owner}/{repo}/pulls/{number}/merge`). When no token is available, the recipe completes git sync + push only (degraded mode).
- **Structured submit:** **`finalize`** only (**`goal_requires_tddy_tools_submit`** is **`true`** for **`finalize`**, **`false`** for **`analyze`** and **`sync-main`**).
- **Primary session document:** None; **`uses_primary_session_document`** defaults to **`false`**; **`approval_policy::recipe_should_skip_session_document_approval`** includes **`merge-pr`**.
- **Artifacts:** **`merge_pr` → `merge-pr-report.json`** in **`SessionArtifactManifest`**.
- **Permissions:** **`PermissionHint::ReadOnly`** for **`analyze`**; **`PermissionHint::AcceptEdits`** for **`sync-main`** and **`finalize`**; allowed tools include **`Bash(git *)`** and **`Bash(tddy-tools *)`**.

## Key types

| Concept | Role |
|---------|------|
| **`GoalId`**, **`WorkflowState`** | String-backed identifiers (serde-transparent); core does not match on fixed goal names. |
| **`WorkflowRecipe`** | Trait: graph, hooks, state machine helpers, permissions, artifacts, backend hints (`GoalHints` / `PermissionHint`). |
| **`TddRecipe`** | Full TDD workflow graph, `TddWorkflowHooks`, parsers, plan task wiring. |
| **`TddSmallRecipe`** | Shortened TDD graph (`plan` → merged **`red`** → **`green`** → **`post-green-review`** → **`refactor`** → **`update-docs`**), `TddSmallWorkflowHooks`, merged red and post-green prompts. |
| **`BugfixRecipe`** | Bugfix workflow graph (**`interview` → `analyze` → `reproduce` → `end`**), relay **`.workflow/bugfix_interview_handoff.txt`**, hooks, and artifact manifest for **`analyze`**, **`reproduce`**, and fix-plan. |
| **`FreePromptingRecipe`** | Minimal graph and hooks for the **Prompting** loop without TDD gates. |
| **`GrillMeRecipe`** | Two goals (**`grill`** → **`create-plan`**); session **`artifacts/grill-me-brief.md`**; repo copy per **AGENTS.md** / **`plans/`** default. |
| **`ReviewRecipe`** | **`inspect` → `branch-review` → `end`**; **`ReviewWorkflowHooks`**; session **`review.md`**; JSON goal **`branch-review`**. |
| **`MergePrRecipe`** | **`analyze` → `sync-main` → `finalize` → `end`**; **`MergePrWorkflowHooks`** (read-only analysis, then worktree setup + git merge); session **`merge-pr-report.json`**; JSON goal **`merge-pr-report`**. |
| **`approval_policy`** | Supported CLI name list and skip rules aligned with **`recipe_resolve`** and acceptance tests. |
| **`recipe_resolve`** | **`workflow_recipe_and_manifest_from_cli_name`**, **`resolve_workflow_recipe_from_cli_name`**, **`unknown_workflow_recipe_error`**, **`WorkflowRecipeAndManifest`**. |

## CLI and services

- **`--goal`** accepted values come from the active recipe’s declared goals (no hard-coded enum in the CLI).
- **gRPC / daemon** use string goals and states; **`DaemonService`** loads the selected recipe via **`workflow_recipe_and_manifest_from_cli_name`** when handling **`StartSession`** (including **`free-prompting`**, **`grill-me`**, and **`review`** when requested).

## Packages

| Package | Responsibility |
|---------|----------------|
| **`tddy-core`** | `WorkflowRecipe` trait, `WorkflowEngine` parameterized by `Arc<dyn WorkflowRecipe>`, session storage, backends, presenter integration. |
| **`tddy-workflow-recipes`** | Concrete recipes, **`recipe_resolve`**, **`approval_policy`**, hooks, parsers, and backend hints per recipe. |
| **`tddy-coder`**, **`tddy-service`**, **`tddy-daemon`**, **`tddy-demo`** | Resolve the active recipe from CLI, config, changeset, or RPC; **new sessions** with no explicit recipe use **`free-prompting`** (same rule as **`changeset.yaml`** when **`recipe`** is absent). |

## Structured output contracts

JSON Schemas for workflow goals (`plan`, `red`, `green`, etc.) live in **`tddy-workflow-recipes`**; **`tddy-tools`** embeds them for `get-schema`, `list-schemas`, and `submit` validation. See [Workflow JSON Schemas](workflow-json-schemas.md) for the registry (`goals.json`), CLI behavior, and links to package-level technical notes.

## Session artifacts and primary planning documents

**Goal IDs** (e.g. `"interview"`, `"plan"`, `"analyze"`, `"reproduce"`, `"prompting"`, `"grill"`, `"create-plan"`) stay stable as wire/API identifiers. (**`grill-me`** is the **recipe** CLI name, not a goal id.) **Filenames and on-disk layout** for the primary planning document and related artifacts are defined by each recipe's manifest (**`SessionArtifactManifest`**, `default_artifacts` / `known_artifacts`), not by fixed defaults inside **`tddy-core`**.

- **`tddy-core`** exposes **`WorkflowRecipe::uses_primary_session_document`** and **`read_primary_session_document_utf8`** for approval gates, plain CLI, and daemon flows.
- **`tddy-workflow`** provides **`artifact_paths`** helpers (`session_dir/artifacts/`, legacy `sessions/<uuid>/` layouts, resolution order).
- **TDD** uses **`prd` → `PRD.md`** in its manifest; **Bugfix** registers **`fix_plan` / `fix-plan.md`** with **`uses_primary_session_document`** **`false`** (no automatic document-approval gate on that path); **Free prompting** does not define a primary planning basename for that approval path; **Grill me** registers **`grill_brief` → `grill-me-brief.md`** without using it for the primary-document approval gate in v1; long-lived copy in the repo follows **AGENTS.md** (**`plans/`** or a **`docs/ft/`**-specified path); **Review** registers **`review` → `review.md`** for tooling and UI discovery.

Custom recipes **declare** artifact keys in manifest; there is no silent core fallback string for the primary planning basename.

## Developer reference (shipped recipes)

This section records how the shipped recipes map to the same product philosophy as the repo’s Cursor-oriented commands.

### TDD (`tdd`)

- **Typical selection:** **`tdd`** when **`--recipe tdd`** is set or **`changeset.yaml`** records **`recipe: tdd`**. **New sessions** without an explicit recipe use **`free-prompting`** unless the CLI or **`changeset.yaml`** supplies a different name (see **Summary**).
- **Start goal:** **`interview`** — clarification before PRD/plan; **`plan`** follows with PRD/TODO-style artifacts; full graph continues with acceptance-tests → red → green → ….
- **Spirit:** Discovery-style elicitation (interview), then structured planning, then tests and implementation.
- **Changeset workflow block:** **`changeset.yaml`** includes an optional **`workflow`** object: **`run_optional_step_x`** (boolean for the post-green branch), **`demo_options`** (strings describing how to run an optional **demo** goal), optional **`tool_schema_id`** (URN tying the block to the **`changeset-workflow`** JSON Schema), and optional branch/worktree fields: **`branch_worktree_intent`** (**`new_branch_from_base`** | **`work_on_selected_branch`**), **`selected_integration_base_ref`**, **`new_branch_name`**, **`selected_branch_to_work_on`**. **`tddy-tools persist-changeset-workflow`** validates a JSON payload against that schema and replaces the **`workflow`** section using an atomic write. **`tddy_core::changeset::merge_persisted_workflow_into_context`** copies persisted values into the engine **`Context`** (including intent keys for hooks and resume) so graph **`goal_conditions`** (e.g. **`run_optional_step_x`**) match the manifest; call sites pass the plan session directory. **`tddy_core::worktree`** applies **`branch_worktree_intent`** during **`setup_worktree_for_session_with_integration_base`** (and the optional chain-base variant): new branch creation from the integration base versus checking out an existing branch in a new worktree path under **`.worktrees/`**.
- **Interview:** System and user prompts require **`tddy-tools ask`** for whether the **demo** goal runs after **green**, for demo execution options, and for persisting **`run_optional_step_x`** / **`demo_options`** (via **`persist-changeset-workflow`**) into **`changeset.yaml`** before PRD-driven planning completes. If the model emits clarification only in assistant text without **`tddy-tools ask`**, the recipe host gate (after **`output`** is staged on **`Context`**) can block with **`WaitForInput`** until the operator answers the recovery batch; answers merge into **`.workflow/tdd_interview_handoff.txt`** and **`changeset.yaml`** **`workflow`** through the same helpers the interview phase uses for structured recovery.

### TDD-small (`tdd-small`)

- **Start goal:** **`plan`** — same planning and PRD-style artifacts as full TDD.
- **Pipeline:** **`plan` → `red` → `green` → `post-green-review` → `refactor` → `update-docs`** — a linear graph without standalone acceptance-tests, demo, evaluate, or validate tasks; **`post-green-review`** carries merged reporting concerns in one **`tddy-tools submit`** payload.
- **GitHub PR awareness in red:** The merged **`red`** prompt surfaces MCP GitHub PR tool names and usage guidance when a GitHub token is present in the environment; without a token, that block is omitted. See [GitHub pull request tools (tddy-tools MCP)](github-pr-tools-mcp.md).
- **Spirit:** Smaller session surface for teams that want TDD discipline without the full optional branches (demo routing, separate evaluate/validate invocations).

### Bugfix (`bugfix`)

- **Start goal:** **`interview`** — bug-focused elicitation ( **`tddy-tools ask`** via **`TDDY_SOCKET`** ) before **analyze** triage; **`plan_refinement_goal()`** is **`analyze`**.
- **Pipeline:** **`interview` → `analyze` → `reproduce` → `end`**. Relay **`.workflow/bugfix_interview_handoff.txt`** is merged into the **analyze** **`prompt`** in hooks. **`analyze`** uses structured **`tddy-tools submit`**; **`reproduce`** confirms or creates a failing test / deterministic reproduction.
- **Artifacts:** **fix-plan** content (e.g. **`fix-plan.md`**) and **`changeset.yaml`** fields from **`analyze`** submit; optional **`workflow.run_optional_step_x`** / **`demo_options`** / **`tool_schema_id`** when elicited in **interview** and persisted.
- **Spirit:** Interview narrows ambiguous reports; combines naming discipline with **`.cursor/commands/reproduce.md`** and **`.cursor/commands/fix-tests.md`** style loops.
- **Session document approval:** **`uses_primary_session_document`** is **`false`** for **bugfix**; **`fix-plan.md`** remains a manifest artifact for context and tooling.
- **Legacy resume:** Persisted **`Init`** (or unknown non-terminal workflow strings) resumes at **`interview`**; advance **`changeset.yaml`** state or start a new session to skip directly to **`analyze`** when appropriate.

### Free prompting (`free-prompting`)

- **Start goal:** **`prompting`** — open-ended agent turns without the TDD multi-goal pipeline.
- **Artifacts:** No PRD-style primary session document on the approval path; session document approval for that mechanism is skipped via **`uses_primary_session_document`** **`false`**.
- **Plain CLI:** A single non-interactive turn (e.g. `--agent fastcontext --recipe free-prompting --prompt "..."`) completes and prints the response instead of erroring, even though the backend never calls **`tddy-tools submit`** or asks a clarification question — see **FreePromptingRecipe** above for the mechanism.
- **Spirit:** Unconstrained iteration when the product does not require plan/PRD or fix-plan gates.

### Grill me (`grill-me`)

- **Start goal:** **`grill`** — clarify using **`tddy-tools ask`** so questions reach the TUI via the socket relay; stream-based **`InvokeResponse.questions`** is an additional path when the backend emits those events. **Next goal:** **`create-plan`** — consumes Q&A and original input, writes **`artifacts/grill-me-brief.md`** (problem, Q&A, analysis, preliminary implementation plan).
- **Artifacts:** **`grill-me-brief.md`** registered on the manifest for tooling/context; v1 does not use the PRD-style primary-document approval gate.
- **Repo copy:** Persist the brief in the target repo per **[AGENTS.md](../../../AGENTS.md)**; default **`plans/<SOME-PLAN-NAME>.md`** when no feature doc path applies.
- **Spirit:** Structured discovery before implementation (interview-style elicitation, then a single planning artifact checked in for the team).

### Review (`review`)

- **Start goal:** **`inspect`** — branch diff context and elicitation without structured **`tddy-tools submit`** on that step.
- **Next goal:** **`branch-review`** — produces **`review.md`** in the session directory via **`tddy-tools submit --goal branch-review`** (schema-validated JSON with **`review_body_markdown`**).
- **Artifacts:** **`review.md`** on the manifest for session file lists and previews.
- **Spirit:** Branch-oriented code review with operator elicitation, then a single persisted markdown review aligned with the same merge-base scope as **`inspect`**.

### Merge PR (`merge-pr`)

- **Start goal:** **`analyze`** — read-only merge feasibility check: fetch origin, diff against integration branch, report whether merge is clean or has conflicts, recommend auto vs manual resolution.
- **Pipeline:** **`analyze` → `sync-main` → `finalize` → `end`**.
  - **`analyze`**: Read-only (`PermissionHint::ReadOnly`). No worktree created. Runs from `output_dir`. Examines branch relationship, lists conflicting files if any, and advises on merge strategy.
  - **`sync-main`**: Creates/selects session worktree via `ensure_worktree_for_session`, then performs the actual merge and conflict resolution (`PermissionHint::AcceptEdits`).
  - **`finalize`**: Submits structured **`merge-pr-report`** outcome (sync strategy, PR number or skip reason, merge SHA or push ref).
- **Worktree isolation:** Before **`sync-main`** runs (not before **`analyze`**), hooks call **`ensure_worktree_for_session`** to create or reuse a session worktree. The read-only analysis runs without worktree overhead.
- **Spirit:** Analyze-then-act: read-only feasibility check before any modifications, deterministic git sync with optional GitHub API merge, safe degradation when no credentials are available.

### Tests

- **Rust:** **`./test -p <pkg>`** from the repo root runs a package's hermetic tests with Bazel, which builds the binaries they start, such as **`tddy-acp-stub`** (the `test_bins` of the package's `BUILD.bazel`).
- **Bugfix interview:** **`tddy-workflow-recipes`** integration targets **`bugfix_interview_acceptance`** and **`bugfix_interview_granular`** cover graph order, submit opt-out on **`interview`**, prompt and handoff contracts, and host-recovery gating; **`tddy-coder`** **`presenter_integration`** includes **`bugfix_workflow_emits_interview_before_reproduce`** for presenter **`GoalStarted`** ordering.
- **Web:** Cypress component/e2e for **`tddy-web`** are **not** included in **`./test`**; run from the repo via **`bun run cypress:component`** / **`cypress:e2e`** under **`packages/tddy-web`** (or root scripts that filter **`tddy-web`**). Ensure workspace install so **`tddy-livekit-rpc-web`** resolves (Vite aliases **`tddy-livekit-rpc-web`** to package source for dev/Cypress).

## Session context and conditional transitions

Workflow transitions read **boolean conditions** from the engine `Context` (declarative `goal_conditions` on `WorkflowTransition`). The TDD recipe supplies keys such as **`run_optional_step_x`** so the full graph branches after green without presenter-specific branching for demo vs evaluate.

**Changeset workflow:** Persisted **`workflow`** fields in **`changeset.yaml`** are the durable record of demo routing intent. **`merge_persisted_workflow_into_context`** applies **`run_optional_step_x`** and non-empty **`demo_options`** into **`Context`** for the same keys the graph reads. Empty **`workflow`** blocks leave those context keys unset; behavior matches an uninitialized context for post-green routing.

**Session storage:** **`tddy-tools set-session-context`** merges JSON into **`.workflow/<session-id>.session.json`** under the session directory (`TDDY_SESSION_DIR`, `TDDY_WORKFLOW_SESSION_ID`). Values sync into the workflow engine context via **`Context::merge_json_object_sync`** before transition evaluation.

**Recipe hooks:** Green-completion hooks in the TDD recipe instruct the agent to call **`tddy-tools ask`**, then **`tddy-tools set-session-context`** with `{"run_optional_step_x":true}` or `{"run_optional_step_x":false}` so the next transition predicate matches.

**Authoring:** Declare **`goal_conditions`** on transitions in workflow JSON; use **`merge_json_object_sync`**-compatible keys in session documents. See [Workflow JSON Schemas](workflow-json-schemas.md) for the goals registry and schema layout.

## Related

- [Coder overview](1-OVERVIEW.md) — capabilities and integration points  
- [Workflow JSON Schemas](workflow-json-schemas.md) — schema ownership, `tddy-tools` CLI, `goals.json`  
- [Planning step](planning-step.md), [Implementation step](implementation-step.md) — goal-level behavior  
- [gRPC remote control](grpc-remote-control.md) — string goals/states in RPC  
