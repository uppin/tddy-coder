# tddy-daemon-rpc

The daemon's RPC-family handlers for `project.ProjectService`, `catalog.CatalogService`,
`exec_tools.ExecToolService` and `work_queue.WorkQueueService` — one struct per family, each holding only
the session-host state that family reads.

## Quick Start

### Build
```bash
scripts/bazel-run.sh build //packages/tddy-daemon-rpc:all
```

### Test
```bash
./test -p tddy-daemon-rpc
```

## Architecture

The crate sits **above** `tddy-session-lifecycle`, the way `tddy-daemon` does: each handler is built
from a `DaemonSessionHost` by `from_host`, shares the host's state through clones of its `Arc`s, and
never holds the host. `RpcHandlers` bundles the four for the composition root and is installed back
on the host as its `DaemonRpcFamilies` port, which is the only way session code reaches these
families. The edge is one-way: nothing below this crate depends on it, not even as a
dev-dependency.

### Code navigation and index warm-up

`CodeNavigationServiceImpl` serves `code_navigation.CodeNavigationService`: the code pane's
bidirectional `CodeSession` (warms the worktree, streams its progress, holds hover / definition /
references while the index loads, answers definition probes, keeps the index alive while open);
definition, references and hover forwarded to the warm index with its state; `WatchCodeIndex`, the
header's passive follow of a session's worktree index (never starts the index daemon); and the plan
calls (`OpenPlan`, `WatchPlan`, `RunPlan`) that show and run a restructure plan, see
[Restructure plans](./docs/architecture.md#restructure-plans).
A session start loads no index: the code pane's `CodeSession`, a navigation request or an agent's
code tool loads it on first use. See [Code navigation](./docs/architecture.md#code-navigation).

### Conversation worktrees

`ExecToolRpcHandler::conversation_worktree` serves `ExecToolService/ConversationWorktree` (`Pull`,
`PullRange`, `Remove`, `Reset`, `Diff`, `Sync`): authorized exactly like `ExecuteTool`, the conversation worktree resolved *under* the
token-resolved session worktree so a foreign conversation id can only name a directory inside the
caller's own session. The operation itself, `run_conversation_worktree_op`, lives in
`tddy-session-lifecycle` because the jail's host bridge serves it too — bound there to the jail's
own session, refusing any other with `PermissionDenied`
(`tests/conversation_worktree_host_bridge_acceptance.rs`). An `ExecuteTool` carrying a
`conversation_id` needs nothing here: the shared route (`run_exec_tool_locally`) runs it in the
conversation's worktree, and `resolve_exec_tool_worktree` refuses an unsafe id before any tool runs.

## Documentation

### Technical implementation (how)
- [Architecture](./docs/architecture.md) — the handlers, `RpcHandlers`, the port, the one-way edge,
  tests
- [Code issues](./docs/code-issues/) — open analyzer findings in this crate
- [Changesets](./docs/changesets/) — applied changeset history

### Product requirements (what)
- [Project concept](../../docs/ft/daemon/project-concept.md)
- [PR stacking](../../docs/ft/coder/pr-stacking.md)
- [Specialized subagents](../../docs/ft/coder/specialized-subagents.md)

## Related Packages
- [tddy-session-lifecycle](../tddy-session-lifecycle/docs/session-service.md) — the host these
  handlers are built from, and the `DaemonRpcFamilies` port
- [tddy-work-queue](../tddy-work-queue/docs/architecture.md) — its interface defines
  `WorkQueueHandler`; `WorkQueueServiceImpl`, the adapter over it, is this crate's
- [tddy-projects](../tddy-projects/docs/project-service.md),
  [tddy-tool-engine](../tddy-tool-engine/README.md) — the project and exec-tool families' traits and
  service adapters
- [`catalog.CatalogService`](docs/catalog-service.md) — its trait, adapter and entry are this crate's
- [tddy-daemon](../tddy-daemon/docs/daemon-endpoint.md) — the composition root that installs
  `RpcHandlers`
