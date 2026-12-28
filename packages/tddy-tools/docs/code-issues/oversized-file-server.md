# oversized-file: server.rs

**Location:** `packages/tddy-tools/src/server.rs`
**Category:** oversized-file
**Detected:** 2026-09-26 by `structural audit` — hand-measured during `/plan-red` Step 2b for the
subagent turn-control changeset
**Metrics:** **2,677 production lines** (the `#[cfg(test)]` module opens after them) · budget 500 ·
**5.4× over**
**Thresholds breached:** length 2,677 > 500
**Restructure:** required — `extract_module --to_file`, `/code-restructuring` territory
**Status:** Open — partially fixed 2026-11-14 (2,553 → 2,289 production lines in #887,
`#orchestrators` 10/11: the six stack git tools left this file for the daemon; the
`spawn-child` relay mapping left `tddy-toolcall`) — unclaimed. Not split: stack-shared —
successor `#orchestrators` nodes edit this file, so the split is deferred to the post-stack
sweep per the stack-branch rule
**Accepted as standing debt:** developer consent, 2026-11-14 — reason: "restructure engine refused" (the B6 remainder; see `docs/dev/todo/2026-11-14-restructure-engine-path-module-blocks-moves.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-26 | 2,488 | first detection |
| 2026-09-26 | 2,652 | +164 for `subagent_resume` (tool, schema, handler, router), `maxTurns` on both schemas, and a shared `take_a_turn`. Deferred with developer consent — see `docs/dev/todo/2026-09-26-seven-files-over-budget-deferred-by-the-subagent-turn-control-change.md` |

| 2026-09-27 | 2,685 | **regressed** by 33. `subagent_new_session_tool` reads a `systemPrompt` override, refuses one aimed at a remotely-routed agent (it cannot reach the conversation over `OpenAgentConversation`), and `subagent_new_session_schema` advertises the parameter |
| 2026-09-27 | 2,677 | −8. `pending_turn_json` and its test moved to `tddy_discovery::subagent_runtime`, beside `prompt_outcome_json` — the two answers a conversation tool can give now live together — against +17 for the provider a conversation and its turns are registered with |
| 2026-10-01 | 2,764 | **worse** by 10 over master's 2,754 production lines in PR #560 (`#agent-worktree` 1/4): the `subagent_end` route, the per-conversation `subagent_config_for_conversation` call and `subagent_cancel`'s worktree discard; `subagent_end` itself is its own module (`subagent_end.rs`) |
| 2026-10-01 | 2,782 | **worse** by 5 over the parent tip's 2,777 (the line before the test module) in PR #562 (`#agent-worktree` 3/4): the `subagent_diff` route. The tool itself is its own module (`subagent_diff.rs`). Split deferred with the rest of the file — see `docs/dev/todo/2026-09-26-seven-files-over-budget-deferred-by-the-subagent-turn-control-change.md`. The 2,764 row above was taken at #560 and is not re-measured on the same basis |
| 2026-10-01 | 2,800 | **worse** by 18 over the parent tip's 2,782 in PR #563 (`#agent-worktree` 4/4): the `subagent_pull` route and the two `droppedPulledCommits` call sites (`take_a_turn`, `subagent_await_tool`). `subagent_pull` and `PullLedger` are their own modules. Split still deferred until `#agent-worktree` lands: #560–#562 all touch this file |
| 2026-10-03 | 2,800 → 2,810 | **worse** by 10 in the caller-sync change (`2026-10-03-agent-worktree-caller-sync`): the two `with_sync_worktree_choice` calls (`subagent_prompt`, `subagent_resume`) and the two `syncWorktree` schema entries. Parser, property and `SYNC_WORKTREE_ARG` live in `sync_worktree_choice.rs`, the port in `worktree_sync_port.rs`, the shared daemon-answer parsing in `worktree_answer.rs`. Deferred with consent (2026-10-03) — see `docs/dev/todo/2026-10-03-caller-sync-grew-over-budget-files.md` |
| 2026-10-04 | — | **touched** by #573 (`#live-plan` 14/15): +5 lines by total file length (3,799 → 3,804) — the gated merge of the `restructure_tools` router in `PermissionServer::new`, whose six tool definitions live in the new `restructure_tools.rs`. The record's production-line count was not re-derived. Not split: the tool module is the shape the record asks for |
| 2026-10-08 | — | **worse** by 23 in #516 (`#keyring` 9/9): 2,808 → 2,831 production lines by the inline-test-block rule on `origin/master` and on the branch (the earlier rows were taken by other counts and are not comparable). The `github-token` request in the two PR tools and `real_gh` / `pr_search_impl`; the client itself is its own module (`github_credential.rs`). Deferred with consent — the file is the subject of the split already deferred above |
| 2026-10-23 | 2,832 → 2,856 | **worse** by 24 in #700 (`#project-home` 5/7), by the inline-test-block rule on `origin/feature/project-home/home-session` and HEAD: the project-home tool defs chained into the registered catalog, `advertised_tools_admitting`, and `list_tools` asking the daemon per listing (refusing on a failed ask). The admission logic is its own module (`exec_tool_admission.rs`, 77 production lines). Not split: stack-shared |
| 2026-10-24 | +6 (wc 3,922 → 3,928) | **worse** by 6 in PR #722 (`#coagents` 3/8): `subagent_resume_tool` parses the `permission` argument and the schema registers it; the parse and the schema property live in the new `permission_answer_arg.rs`. Not split: stack-shared |
| 2026-10-26 | 3,037 → 3,085 | **worse** by 48 in #758 (`#start-parity` 9/9), by the inline-test-block rule on `origin/feature/start-parity/disk-refresh` and HEAD: `spawn_conversation` takes `StartSession`'s arguments (`SpawnConversationInput` advertised under `StartSession`'s schema), the new `spawn_conversation_status` / `spawn_conversation_cancel` tools and their dispatch arms, and the shared `relay_to_daemon`. Split deferred by developer instruction (code issues recorded, not solved, in the `#start-parity` stack) |
| 2026-11-12 | −5 (wc 4,161 → 4,156) | **touched, smaller** in #879 (`#orchestrators` 2/11): `pr_stack_status_impl` and `addressed_pull_number` read the stack through `read_session_stack` instead of the changeset |
| 2026-11-14 | 3,080 → 2,553 | **improved** by 527 in #884 (`#orchestrators` 7/11), by the module-level `#[cfg(test)]` rule on the base and HEAD: the eleven stack plan/read `#[tool]` methods and their helpers left for the daemon exec-tool family (`tddy-tool-engine::stack_tools` + `tddy-daemon-rpc`); what remains here is their dynamic dispatch arm. Not split: stack-shared — `#orchestrators` 10/11 edits this file next |
| 2026-11-14 | 2,553 → 2,289 | **improved** by 264 in #887 (`#orchestrators` 10/11), by the same rule on the base and HEAD: the six stack git `#[tool]` methods, their input structs and helpers left for the daemon exec-tool family (`tddy-tool-engine::stack_git_tools` + `tddy-daemon-rpc`); what remains here is their dynamic dispatch arm. Not split: stack-shared — successor `#orchestrators` nodes edit this file, deferred to the post-stack sweep |
| 2026-12-26 | 2,910 total | **worse** by 1 total line (2,909 → 2,910): `#flat-deps` 9/15 (#1379), the `Fs` port passed on. Not split |

## What the tool found

No tool. This is a `wc -l` and a `grep -n '#\[cfg(test)\]'`, which is exactly the measurement the
`oversized-file` category is defined on — production lines before the first test module. The inline
`#[cfg(test)]` at `:39` is a branch inside `permission_relay_socket_path`, not the test module; the
module is at `:2489`.

**Not measured:** per-function complexity, nesting depth, CRAP. The CRAP pipeline
(`tddy-tools analyze coverage` + `report`) was not run for this package. "Not measured" is not
"clean" — a file this size very likely carries complexity findings too, and nobody has looked.

## Why it matters here

This one file holds **the entire `subagent_*` MCP surface** — all six tools' declarations, schema
builders, handlers and the router — alongside the permission server, the exec-tool routes and the
advertisement gating. Concretely:

- `subagent_new_session` `:1739-1799`, `subagent_prompt` `:1812-1906`, `subagent_await` `:1913-1934`,
  `subagent_cancel` `:1937-1980`, `subagent_list` `:1984-1987`, `subagent_status` `:2132+`
- the router `subagent_tool_router()` `:2353-2487` and the schema builders `:2247-2349`
- `advertised_tools()` `:400-425`, which gates the whole surface on the live roster

Any change to the subagent contract is a change to this file, and a reviewer has to hold 2,488
lines to know whether the change is local. That is the cost being paid, repeatedly: this is the
third changeset in two months to edit the subagent tool block.

## What would close it

The subagent tool surface is the obvious seam and would take roughly a thousand lines out on its
own: the six declarations, their schema builders and their handlers form a contiguous concern with
one entry point (`subagent_tool_router`) and one gate (`advertised_tools`). Anchor with
`tddy-tools restructure anchors`, never by hand, and prove it with `restructure check --deep`
against a warm index (`./run-index-daemon`).

**Deliberately not done in the changeset that detected it.** The developer chose to record rather
than restructure, so that
[`2026-09-26-subagent-turn-control-and-honest-tool-failure`](../../../../docs/dev/changesets/2026-09-26-subagent-turn-control-and-honest-tool-failure.md)
stays one reviewable PR rather than burying a behaviour change under a mechanical one. That
changeset adds a seventh tool (`subagent_resume`) and `maxTurns` to an existing one, so expect the
next measurement to be higher, not lower.

## Verified by hand

2026-09-26 — Opened the file and confirmed the `:39` `#[cfg(test)]` is an inner attribute on a block
inside a function rather than a module, so the naive "first `#[cfg(test)]`" reading (which gives 38)
is wrong and 2,488 is the real figure. Confirmed the subagent block is contiguous from `:1679`
(`SUBAGENT_PROMPT_GRACE`) through `:2487` (end of `subagent_tool_router`) with no interleaved
unrelated items, so the seam named above is real. Did **not** verify that extracting it passes
`restructure check` — that has to be run before anyone relies on the estimate.
| 2026-10-25 | 2,970 → 2,984 | **worse** by 14 in PR #727 (`#coagents` 8/8), by the module-level `#[cfg(test)]` rule (wc 4,039 → 4,053): `subagent_resume_tool` reads `deferPermissionToUser`, `take_a_turn` reports `awaitingUser`, and the schema registers the argument; the parse and the property live in `permission_deferral_arg.rs`. Not split: deferred to the `#coagents` sweep node by the developer (2026-10-25) |
| 2026-10-25 | 2,984 → 3,036 | **worse** by 52 in PR #776 (`#coagents` 9/9), by the module-level `#[cfg(test)]` rule: `subagent_cancel_tool` asks the daemon to cancel only the turn, `subagent_close_tool` and `close_conversation` carry the close it used to do, and `subagent_cancel_tool_definition` makes the advertised text testable. Not split: the developer deferred every code issue of the `#coagents` stack past its sweep node too (2026-10-25), so this is left for after the stack lands |

| 2026-11-14 | 2,289 → 2,024 | **partially fixed** in the `#orchestrators` sweep (B6): the first subagent group (`SUBAGENT_NEW_SESSION` … `subagent_resume_tool`) was extracted to `server::subagent_tools` (296 lines) via `extract_module`. The remaining B6 moves (`turns`, `status`, `schemas`, `approval`, `dynamic_tools`, `tool_inputs`) are **refused by the restructure engine in this crate**: every `move_item`/`move_impl_members` plan fails `check --deep` on the crate's unrelated `#[path]` module (`mod notify_cli_unit_tests;` in `notify_cli.rs`), and the `approval` seam is `impl PermissionServer` members, which `extract_module` cannot take. Under green-yolo consent an engine refusal is not done by hand, so B6 stops here with the record open. |
| 2026-12-26 | 1947 | **better** by 84 (2031 → 1947): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
