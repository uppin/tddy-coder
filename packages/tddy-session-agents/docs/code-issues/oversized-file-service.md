# oversized-file: service.rs

**Location:** `packages/tddy-session-agents/src/service.rs`
**Category:** oversized-file
**Detected:** 2026-09-26 by `structural audit` — `/pr-wrap` step 3.5 file-length gate on PR #545
**Metrics:** **1,062 production lines** (counted to the module-level `#[cfg(test)]`) · budget 500 ·
**2.1× over**
**Thresholds breached:** length 1,062 > 500
**Restructure:** required — `extract_module --to_file`, `/code-restructuring` territory
**Status:** Open — unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-26 | 877 | first detection, at PR #545's merge-base |
| 2026-09-26 | 1,055 | +178 in PR #545: `ResumeAgentConversation`, the shared `take_a_turn`, `TurnOnAConversation`, and the message-descriptor frame builders |

| 2026-09-27 | 1,062 | **regressed** by 7. The `MaxTokens` stop reason gained its wire spelling, with a `TODO` noting that `AgentMessageDescriptor.tool_calls` still carries tool *names* only — so a turn run on a remote daemon reports empty tool-call arguments |

## What the tool found

`wc -l` to the module-level `#[cfg(test)]`, which is how the `oversized-file` category is defined.
Not measured: complexity, nesting, CRAP — the CRAP pipeline has never been run against this
package, and "not measured" is not "clean".

## Why it matters here

`SessionAgentServiceImpl` serves **ten** RPCs in one file — the roster four
(`Attach`/`Detach`/`List`/`Stream`), the conversation four
(`Open`/`Prompt`/`Resume`/`Cancel`) and the two state reports — each with its own peer-forwarding
branch, and now a shared turn path beneath two of them. The conversation half is the part that
moves when anything about turns changes: PR #545 touched it, and the roster half not at all.

## What would close it

The conversation half is the obvious seam: `open_agent_conversation`,
`prompt_agent_conversation`, `resume_agent_conversation`, `cancel_agent_conversation`,
`take_a_turn`, `TurnOnAConversation` and the frame builders form a contiguous concern with one
entry point per RPC. That is roughly 500 lines, leaving the roster and reporting halves near 550 —
so a second, smaller cut is needed to clear the budget outright.

Anchor with `tddy-tools restructure anchors`, never by hand; prove with `restructure check --deep`
against a warm index (`./run-index-daemon`).

**Deferred with developer consent in PR #545** — decomposing here would have added a mechanical
diff larger than the behaviour change it accompanied. See
`docs/dev/todo/2026-09-26-seven-files-over-budget-deferred-by-the-subagent-turn-control-change.md`.

## Verified by hand

2026-09-26 — Confirmed the count is to the module-level `#[cfg(test)]` and not an in-function
`#[cfg(test)]` branch (the naive reading under-reports; it scored a sibling file at 38 lines
instead of 2,488). Confirmed the ten RPCs and that the conversation four are contiguous. Did
**not** run `restructure check`, so the seam estimate is arithmetic, not a proven plan.
| 2026-09-28 | 1,076 | +7 in PR #553: the `message_descriptor` frame builder maps one more field (`result_summary_json`) |
| 2026-09-28 | 1,122 | +46 in PR #556 (`#subagent-control` 4/5): the `yield_conditions_json` request parsing (now erroring on an unparseable payload as documented) and the `fired_condition_json` chunk framing |
| 2026-09-28 | 1,149 | +27 more in PR #557 (`#subagent-control` 5/5): `turn_request()`'s replacement parsing composed with the yield-conditions parse, and the resume framing |
| 2026-10-24 | 1,149 → 1,155 | **worse** by 6 in PR #722 (`#coagents` 3/8): the resume's `permission_answer_json` composed into `turn_request()`, the `PermissionRequested` stop-reason spelling and the final frame's `permission_request_json`. The JSON codec lives in the new `permission_wire.rs`. Not split: stack-shared (later `#coagents` nodes modify it) — after the stack lands |
| 2026-10-24 | 1,155 → 1,191 | **worse** by 36 in PR #723 (`#coagents` 4/8): `local_conversation` (opens the recorder before the conversation is reachable) and the recorded-turn call; the failed-turn replies moved to `TurnError::into_reply`. The recorder itself lives in the new `conversation_recorder.rs` (406) and `conversation_transcript.rs` (172). Not split: stack-shared — after the stack lands |
| 2026-10-25 | 1,189 → 1,203 | **worse** by 14 in PR #724 (`#coagents` 5/8): `attach_session_agent` refuses a re-attach under the other placement before admission, and the open path passes the conversation id. The placement logic lives in the new `agent_placement.rs` and `clone_placement.rs`. Not split: stack-shared (#723 and later `#coagents` nodes modify it) — after the stack lands |
| 2026-10-25 | 1,203 → 1,209 | **worse** by 6 in PR #726 (`#coagents` 7/8): `close_agent_conversation` and the session-close path tell `sessions.conversation_closed` about each local conversation, so its approval route is removed. Not split: stack-shared; deferred to the `#coagents` sweep node by the developer (2026-10-25) |
| 2026-10-25 | 1,209 → 1,436 | **worse** by 227 in PR #727 (`#coagents` 8/8): `answer_agent_permission` and `claim_for_answer` (the user's answer route, its deferred-only gate and the remote forward), the resume path's status-row writes, and `cancel_agent_conversation`'s cancel recording (`record_cancelled_request`). The status row, the answer forward and the permission wire have their own modules (`conversation_status.rs`, `conversation_answer_forward.rs`, `permission_wire.rs`). Not split: deferred to the `#coagents` sweep node by the developer (2026-10-25) |
| 2026-10-25 | 1,436 → 1,604 | **worse** by 168 in PR #776 (`#coagents` 9/9): `cancel_agent_conversation`'s `keep_conversation` branch with `cancel_local_turn` and `cancel_remote_turn`, the session check (`conversation_not_open`, `remove_on`), the failed-open guard `OpeningConversation`, and the activity hub passed to every status-row write. The route lookup lives in `agent_conversations.rs` (`TurnCancelRoute`). Not split: the developer deferred every code issue of the `#coagents` stack past its sweep node too (2026-10-25), so this is left for after the stack lands |
| 2026-12-26 | 1,604 → 1,607 | **worse** by 3: `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 1,607 → 1,607 | **unchanged**: #1588 changes one import path |
| 2026-12-31 | 1,610 → 1,612 | **worse** by 2 in #1666 (`#flat-t4` 61): two longer interface paths wrap. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-31-flat-t4-discovery-callers-grew-oversized-files.md) |
