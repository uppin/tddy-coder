# The callers that still depend on `tddy-core` after `#flat-t4` 25

**Added:** 2026-12-30, by `/pr-wrap` on PR #1590.

Five allowlist rows that #1590 planned to cut stand, because each caller names an item that has no
interface or library to be named from:

| Row | Caller | What it still needs |
| --- | --- | --- |
| `P4` | `tddy-acp` | `tddy-presenter`'s values (`PresenterEvent`, `ActivityEntry`, `AppMode`, ...); it has no `:api` |
| `P242` | `tddy-service` | the same |
| `P385` | `tddy-tui` | the same |
| `P59` | `tddy-cli-sessions` | `WorkflowController` and `WorkflowRecipe` (`tddy-workflow-engine`, no `:api`); `ToolcallRpcService`, `stdio_framing`, `StubBackend` (implementations, to be injected) |
| `P220` | `tddy-projects` | three `tddy-git` rules: a `GitPlumbing` method, the rule moved into the api, and the port threaded through the `effective_*` callers in five crates |

The callers that use `tddy-core`'s own modules (`changeset`, `error`, `output`, `ssh_exec`,
`testing`) wait for those modules to be housed first.

Line budget: #1590 grew four files that were already over 500 production lines by two or three lines
each (import and injection lines only), and did not split them: `tddy-coder/src/run.rs` (2,349),
`tddy-sandbox-runner/src/runner.rs` (2,296), `tddy-sandbox-app/src/main.rs` (1,035) and
`tddy-tools-cli/src/main.rs` (529). The first three have code-issue records.
