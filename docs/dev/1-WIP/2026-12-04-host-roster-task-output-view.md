# Changeset: a task's output view follows its log live, pages back and jumps to the tail

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 2 — one web package plus its stories, in-memory RPC component tests, no proto change
**Streak**: `#host-roster` 2/10 — `feature/host-roster/task-output-view`
**PR**: [#1121](https://github.com/uppin/tddy-coder/pull/1121) (draft)

## Initial Discovery

[2026-12-04-host-roster-task-output-view-initial-discovery.md](./2026-12-04-host-roster-task-output-view-initial-discovery.md)
— Exploration 4 § web streaming is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-09-15-rpcservice-has-no-cancellation-surface.md](../todo/2026-09-15-rpcservice-has-no-cancellation-surface.md) | **Reference.** The LiveKit transport ignores `AbortSignal` on server streams: the view must stop rendering a stream it abandoned (guard by a per-subscription token) rather than rely on the abort. |

## Affected Packages

- **tddy-workspace-web**: `src/tasks/` — `TaskLogView`, `useTaskLog`, `TaskOutputPane` switch
- **tddy-storybook**: `src/tddy-workspace-web/` — `TaskLogView` stories

## Related Feature Documentation

- PRD: [docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md](../../ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md)
- [docs/ft/daemon/background-tasks.md](../../ft/daemon/background-tasks.md) § web

## Summary

`TaskLogView` renders a task's log channel: opens at the tail, follows live, loads earlier pages,
marks stderr, shows the end state, offers "Jump to latest" when scrolled away. `TaskOutputPane` uses it
for `CHANNEL_KIND_LOG`; the roster (n10) mounts it for a running start/stop.

## Responsibility

- `useTaskLog({ client, taskId, daemonInstanceId?, pageSize })` →
  `{ lines, firstOffset, hasEarlier, loadEarlier(), status, following, setFollowing(), error }`.
- `TaskLogLines` — the presentational log (props in, callbacks out); the stories render it, because
  `tddy-storybook` stories are props-only (no RPC backend).
- `TaskLogView` (props `{ taskId, daemonInstanceId?, pageSize?, maxLines? }`; `task-log-view` is the
  scrolling element; test ids
  `task-log-view`, `task-log-line-<offset>`, `task-log-load-earlier`, `task-log-jump-latest`,
  `task-log-end-state`).
- `TaskOutputPane` choosing `TaskLogView` for a log channel.
- Stories: running, finished ok, failed with stderr, empty, long log.

## Boundaries

- No proto or daemon change (n1 owns `ReadTaskOutput`, `WatchTask{from_offset}`).
- No roster mounting (n10). No grep UI.
- PTY/byte channels keep `TaskChannelOutput`.

## Placement

**Streak:** `#host-roster` — n2 of 10
**Unit:** stack `task-log` — position 2 of 10 (n1 · **n2** · n3 · … · n10)
**Base:** `feature/host-roster/task-log` (n1)
**Why stacked:** compiles against n1's generated `tasks_pb` surface (`ReadTaskOutput`,
`TaskLogLine`, `from_offset`). **Flattened:** nothing above depends on it except n10; n3–n9 sit above
it only because a stack is a line — they could merge without it.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log (#1120) | `ReadTaskOutput`, `WatchTask.from_offset`, `TaskOutputEvent.log_line`, `CHANNEL_KIND_LOG`, `TaskLogLine` in `tasks.proto` (generated `tddy-client-web/gen/tasks_pb`) | calls them through `useDaemonClientFor(TaskService, …)`; tests answer them from an in-memory backend | change the proto, add RPCs, or implement anything daemon-side |

## Draft PR contract

First push: `useTaskLog` and `TaskLogView` with their props/return types and empty bodies, the
`TaskOutputPane` switch, the stories, and the failing Cypress specs below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — every spec mounts the view over `anInMemoryRpcBackend` answering
n1's RPCs; n1's daemon behaviour is not exercised.
**Concurrent with:** n1
**Blocks:** n10 (surface: it mounts `TaskLogView`)

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [ ] `useTaskLog`: tail read, follow from `next_offset`, page earlier, end state, abandoned-stream guard
- [ ] `TaskLogView`: lines with stderr marking, load earlier, jump to latest, end state, bounded DOM window
- [ ] `TaskOutputPane` switch for log channels
- [ ] Stories (5) and Cypress specs

## Technical Changes

### State A

`packages/tddy-workspace-web/src/tasks/`: `TaskOutputPane.tsx` (63 lines) picks a channel tab and
renders `TaskChannelOutput` (27) → `useTaskChannelStream.ts` (`client.watchTask`, `for await`,
`TextDecoder` into a terminal). No paging, no offsets.

### State B

```ts
export interface TaskLogLineView { offset: bigint; unixMs: bigint; stream: "stdout" | "stderr" | "info"; text: string }
export interface UseTaskLog {
  lines: TaskLogLineView[]; firstOffset: bigint; hasEarlier: boolean; loadEarlier(): Promise<void>;
  status: TaskStatusProto; exitCode?: number; errorMessage?: string;
  following: boolean; setFollowing(v: boolean): void; error?: string;
}
export function useTaskLog(args: { taskId: string; daemonInstanceId?: string; pageSize?: number; maxLines?: number }): UseTaskLog;
export function TaskLogView(props: { taskId: string; daemonInstanceId?: string; pageSize?: number; maxLines?: number }): JSX.Element;
```

Flow: `ReadTaskOutput{tail: pageSize}` → render → `WatchTask{channel_id: "log", from_offset:
next_offset}` → append live lines (drop the oldest beyond `maxLines`, default 5 000, keeping
`hasEarlier` true) → on status event show the end state. `loadEarlier` reads
`ReadTaskOutput{from_offset: max(first − pageSize, 0), limit}`.

### Delta

- **tddy-workspace-web**: `src/tasks/useTaskLog.ts`, `src/tasks/TaskLogView.tsx` (new),
  `TaskOutputPane.tsx` (switch), package exports.
- **tddy-storybook**: `src/tddy-workspace-web/TaskLogLines.stories.tsx`.
- **cypress support**: `aTaskLogBackend`, `aLogLine`, `logLines` in `cypress/support/rpc/taskRpcs.ts` (a scripted
  in-memory log: tail/offset reads, a follow the test appends to, an end state).

## Implementation Milestones

- [ ] Hook: tail + follow
- [ ] Hook: page earlier + window bound + end state
- [ ] View + stories
- [ ] Pane switch

## Testing Plan

Cypress component tests with `mountWithRpc` + `anInMemoryRpcBackend` (streams scripted line by line);
no `cy.intercept`. Stories render-checked by `tddy-storybook`'s `storiesRender.test.tsx`.

## Acceptance Tests

**tddy-workspace-web** — `packages/tddy-workspace-web/cypress/component/TaskLogViewAcceptance.cy.tsx`
- `opens a running task at its last lines and then shows each new line as it arrives`
- `loads the previous page above the first line when Load earlier is pressed`
- `marks stderr lines apart from stdout lines`
- `shows exited 0 when the task completes`
- `shows the failure message when the task fails`
- `stops following when scrolled up and resumes on Jump to latest`

**tddy-workspace-web** — `packages/tddy-workspace-web/cypress/component/TaskOutputPaneLogChannel.cy.tsx`
- `shows the log view for a log channel`
- `shows the terminal view for a pty channel` — passes today; a regression guard for the PTY path

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** the two specs, run alone (`bun run cypress:component --spec …`, unsandboxed):
7 failing for the missing view (`task-log-line-*` / `task-log-view` never rendered), the PTY guard passing.
`tddy-storybook` `storiesRender.test.tsx`: 19 pass. The `TaskOutputPane` switch is part of green (`TODO(task-output-view)`).

## Decisions & Trade-offs

- **Bounded DOM window** (5 000 lines): a multi-hour Coder build log must not grow the page without
  bound; earlier lines stay one "Load earlier" away.
- **In `tddy-workspace-web`**, next to the existing task UI, so the roster (n10) imports it rather
  than duplicating it.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-task-output-view-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
