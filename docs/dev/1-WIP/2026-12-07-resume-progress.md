# Changeset: a resume streams its progress to the Resume toast

**Date**: 2026-12-07
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto contract (two streaming RPCs), several crates (service, agent-launch, session-lifecycle, ui-web, session-web), progress sink through the remote launch steps
**Base**: `feature/live-truth/agent-run-record` (n1, #1180)
**PR**: [#1181](https://github.com/uppin/tddy-coder/pull/1181)

## Initial Discovery

[2026-12-07-resume-progress-initial-discovery.md](./2026-12-07-resume-progress-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-11-22-coder-target-resume-shows-no-progress.md](../todo/2026-11-22-coder-target-resume-shows-no-progress.md) | ✅ **RESOLVED HERE**, for the "visible" half. The batching half ("fewer `coder ssh` calls") stays open; the entry is edited down to it at wrap. |
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (541) | **During, claimed by this PR (#1181).** Threading the sink grows `resume.rs`, so `/pr-wrap` 3.5 splits it. |
| `packages/tddy-agent-launch/docs/code-issues/complexity-svc-resume-session-resume-session-at-session-coordinate.md` (CRAP 462, unclaimed) | **During.** The sink parameter touches the function. Its record must not get worse, and the streamed path's tests cover it for the first time. |
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` (572) | **Unrelated.** This node does not edit `SessionsDrawerScreen.tsx`. |

## Affected Packages

- `tddy-service`: proto.
- `tddy-agent-launch`: the resume and ensure-home take a progress sink.
- `tddy-session-lifecycle` (or `tddy-daemon-rpc`, wherever `ResumeSession` is dispatched): the two streaming handlers.
- `tddy-session-files`: the sink, reused as it is.
- `tddy-ui-web`: the `Toast` progress slot.
- `tddy-session-web`: `DormantAgentTerminal`, the resume action and a `ResumeProgress` list.

## Related Feature Documentation

- [PRD-2026-12-07-resume-progress.md](../../ft/daemon/1-WIP/PRD-2026-12-07-resume-progress.md)
- `packages/tddy-service/docs/start-session-phases.md`

## Summary

- **`StreamResumeSession`** has two modes: resume (re-attach or relaunch), and re-attach-only. It streams `StartPhase` (with the new steps `REATTACH` and `SESSION_FILES`), keep-alives, remote calls, and one `ResumeSessionResponse`.
- **`StreamEnsureProjectHomeSession`** streams the same progress for the project main.
- **The stopped Agent tab's Resume toast** lists the steps as they arrive.

## Responsibility

- **Proto (`session.proto`).** This node owns:
  - `rpc StreamResumeSession(StreamResumeSessionRequest) returns (stream ResumeSessionEvent)`;
  - `rpc StreamEnsureProjectHomeSession(EnsureProjectHomeSessionRequest) returns (stream EnsureProjectHomeSessionEvent)`;
  - the messages `StreamResumeSessionRequest { session_token, session_id, ResumeMode mode }`, `ResumeMode` (`RESUME_MODE_RESUME = 0`, `RESUME_MODE_REATTACH_ONLY = 1`), `ResumeSessionEvent` and `EnsureProjectHomeSessionEvent`;
  - the `StartPhase.Step` values `STEP_REATTACH = 5` and `STEP_SESSION_FILES = 6`.
- **Daemon.**
  - The resume and ensure-home paths take `&AttachmentProgressSink`. The unary paths pass `discarding()`.
  - The two streaming handlers.
  - `REATTACH_ONLY` refuses with `FAILED_PRECONDITION` and never relaunches.
- **`tddy-ui-web`.** `Toast` gains `progress?: React.ReactNode`.
- **`tddy-session-web`.**
  - `resumeProgress.ts`: `ResumeProgressState`, `RESUME_STEP_LABELS`, `NO_RESUME_PROGRESS`, `ResumeProgressListener`, and the reducer `resumeProgressAfter(state, event, nowMs)`.
  - `ResumeProgressList.tsx`: the list component. It is not named `ResumeProgress.tsx`, because on a case-insensitive filesystem that name shadows `resumeProgress.ts`.
  - `useSessionAttachment.resumeSession(…, onProgress?)` streams the resume and reports each event.
  - `DormantAgentTerminal`'s `onResume(onProgress?)` feeds the list in the toast.
  - The in-memory test backend serves `StreamResumeSession`: scenario `streamResumeSession`, control `streamedResumes`. Its default answers with the unary resume's result.
- **Compile-only touches that the proto change forces:**
  - `tddy-tool-engine` `start_ledger/progress_fold.rs` names the two new steps.
  - The `SessionService` implementors forward the two RPCs (`service.rs`, `test_util.rs`, and the `tddy-tools-cli` wire fixture).
  - `tddy-service/tests/unbundle_service_split.rs` registers them in `RESIDUAL_METHODS`.
  - The regenerated `session_pb.ts` files in `tddy-client-web` and `tddy-rust-typescript-tests`.

## Boundaries

This node does **not**:
- start a resume by itself on selection (n5);
- read `SessionEntry.liveness` (n3/n4);
- change the unary `ResumeSession` or `EnsureProjectHomeSession` answers;
- batch the remote steps;
- change the project main entry's click flow (n5 consumes `StreamEnsureProjectHomeSession`).

## Placement

**Streak:** `#live-truth`, n2 of 5.
**Unit:** stack `agent-run-record`, position 2 of 5 (n1 · **n2** · n3 · n4 · n5).
**Base:** `feature/live-truth/agent-run-record` (n1).
**Why stacked:** n5 consumes this node's streamed resume and its toast progress. The stack is flattened: this node has **no dependency on n1**, and sits above it only because `gh stack` is linear. That costs n3 to n5 a wait on this node's merge.

## Dependencies

None in the streak. It sits above n1 only for the linear line.

## Draft PR contract

The first push is:
- the proto messages and RPCs (generated code compiles);
- the daemon handlers registered, returning `unimplemented` from `// TODO(resume-progress): implement` bodies;
- the sink parameter added to the resume and ensure signatures;
- `Toast.progress`, `resumeProgressAfter`, `ResumeProgress` and `streamResume` declared;
- the failing tests below.

## Green wave

**Wave:** 1 of 3.
**Greenable independently:** yes. The daemon tests run the stand-in target and fake tmux, and the web tests use `mountWithRpc` + `anInMemoryRpcBackend` streaming fixtures.
**Concurrent with:** n1 (#1180).
**Blocks:** n5, whose reactivation tests exercise this node's streamed resume and progress toast.

## Scope

- [x] Proto: the two streaming RPCs, their messages, and two new steps.
- [x] The resume and ensure-home report phases and remote calls to a sink.
- [x] The streaming handlers, including `REATTACH_ONLY`.
- [x] `Toast` progress slot.
- [x] Resume progress list in the stopped Agent tab's toast.

## Technical Changes

### State A

- `ResumeSession` is unary (`session.proto:38,297-311`). `svc_resume_session.rs:34-230` and `opencode_cli_spawn/resume.rs:35-160` take no sink.
- Start progress exists (`StreamStartSession`, `AttachmentProgressSink` in `packages/tddy-session-files/src/attachment_progress.rs:58-190`).
- The web (`packages/tddy-session-create-web/src/startProgress.ts`, `CreateSessionStartProgress.tsx`) shows it on create only.
- The toast shows only `busy` (`DormantAgentTerminal.tsx:117-134,186-191`; `packages/tddy-ui-web/src/toast.tsx:14-51`).

### State B

The resume and ensure-home both emit progress when streamed. The Resume toast over a stopped Agent tab shows the steps, the running step's elapsed time, and the remote call in flight.

### Delta

Per the Responsibility section. The handlers live next to the unary ones.

## Implementation Milestones

- [x] Proto compiles in Rust and TypeScript.
- [x] A streamed resume of a host tmux session emits `REATTACH`, `SESSION_FILES` and `AGENT`.
- [x] A streamed resume of a stand-in target emits `remote_call` events.
- [x] `REATTACH_ONLY` refuses a gone tmux session, and launches nothing.
- [x] A streamed ensure of a stopped main emits `WORKTREE` and the resume phases, then `resumed`.
- [x] The toast lists the steps, and keeps the error on failure.

## Testing Plan

- Daemon: integration tests in `tddy-session-lifecycle/tests/`, over the stand-in target and `FakeTmuxLocation`, asserting the event sequence.
- Web: Cypress component tests with `mountWithRpc` + `anInMemoryRpcBackend` (a streamed fixture), plus `bun test` for the reducer.

## Acceptance Tests

| Test | File |
|---|---|
| `a_streamed_resume_of_a_live_tmux_session_reports_its_reattach_then_the_result` | `packages/tddy-session-lifecycle/tests/claude_cli_tmux_reattach_acceptance.rs` |
| `a_streamed_resume_of_a_session_whose_tmux_is_gone_reports_its_files_and_agent_then_the_result` | same |
| `a_reattach_only_resume_of_a_session_whose_tmux_is_gone_fails_and_launches_no_agent` | same |
| `a_streamed_resume_of_a_target_session_reports_each_remote_call_it_ran` | `packages/tddy-session-lifecycle/tests/remote_target_tmux_reconnect/mod.rs` |
| `a_streamed_ensure_of_a_stopped_main_reports_the_worktree_and_resume_phases_then_resumed` | `packages/tddy-session-lifecycle/tests/ensure_project_home_session_acceptance.rs` |
| "lists the resume's steps as the daemon reports them" | `packages/tddy-session-web/cypress/component/DormantAgentTabAcceptance.cy.tsx` |
| "keeps the failure, and the step it failed in, after a streamed resume fails" | same |

The daemon tests live in the harnesses that already make a resumable session (private tmux, stand-in target, project-home world) rather than in a new file.

Unit tests:

| Test | File |
|---|---|
| `resumeProgressAfter` orders the steps, marks done on END, and keeps the last remote call | `packages/tddy-session-web/src/resumeProgress.test.ts` |
| `Toast` renders its progress slot under the message | `packages/tddy-ui-web/cypress/component/Toast.cy.tsx` |

## Technical Debt & Production Readiness

- **Pre-existing on master:** clippy on crates that depend on `tddy-session-activity` stops at that crate's unused import (see #1180's changeset). Builds of `tddy-service`, `tddy-session-lifecycle`, `tddy-tools-cli` and `tddy-tool-engine` (with tests) pass.

## Red state (contract commit)

| Test | Fails with |
|---|---|
| the five daemon acceptance tests | `Unimplemented: StreamResumeSession is not implemented yet` (and the `StreamEnsureProjectHomeSession` equivalent) |
| `DormantAgentTabAcceptance` (2 new) | the toast's unary resume finishes at once: no step list and no error. The 8 existing specs still pass |
| `Toast.cy.tsx` "shows what its action is doing under its message" | the progress slot is not rendered |
| `resumeProgress.test.ts` (3) | the reducer returns its input |
| `unbundle_service_split` | passes, with the two RPCs registered |

## Decisions & Trade-offs

- **Reuse `StartPhase` and the start events** rather than a parallel resume vocabulary. The web reducer of a start already understands them.
- **Keep the unary calls.** Orchestrator tools and non-interactive callers use them, and they now run the same code with a discarding sink.
- **`REATTACH_ONLY` lives here**, not in n5, because it is a daemon mode of the resume.
- **The resume probes its tmux once, early**, and decides both the re-attach-only refusal and which steps get phases from that one probe; the launch re-probes, and a re-attach-only launch refuses a session that died between the two probes rather than starting afresh.
- **A streamed ensure is answered by the daemon the request names.** A request routed to a peer is refused with `unimplemented` — relaying it would carry the result but none of the progress it exists to report. The unary ensure still forwards as it always did.
- **Only the CLI-harness resume reports phases.** A sandboxed session's jail relaunch and a tool session's respawn report nothing on the stream (recorded in the backlog, `docs/dev/todo/`), and their resumes behave exactly as the unary ones do.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-07-resume-progress-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
