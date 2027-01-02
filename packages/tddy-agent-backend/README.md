# tddy-agent-backend

The coding-agent backends — Claude Code, Claude over ACP, Codex, Codex over ACP, Cursor, and the mock and stub backends — with the stream parsers for their CLI output, token accounting, and the hook and argv builders they launch with.

## Quick Start

```bash
scripts/bazel-run.sh build //packages/tddy-agent-backend:all
./test -p tddy-agent-backend
```

## Dependencies

| Crate | Why |
|---|---|
| `tddy-workflow` | `GoalHints`, `PermissionHint`, `GoalId`, the question and progress types |
| `tddy-session-store` | `atomic_file`, `error` |
| `tddy-toolcall` | the submit-result channel and transition handler |

It never depends on `tddy-core`. `packages/tddy-core/tests/core_facade_shape.rs` pins the
dependency order of every crate carved out of `tddy-core` and holds each at or under 10,000
production lines.

## Module layout

| Module | Owns |
|---|---|
| `backend` | `CodingBackend`, `SpecBackend`, `SharedBackend`, every backend, `InvokeRequest`/`InvokeResponse`, `ToolExecutor` |
| `stream` | the Claude, Cursor and Codex stream parsers, `ProgressEvent` |
| `token_accounting` | `TokenUsage`, `ConversationRecord` |
| `claude_argv`, `claude_hooks`, `cursor_hooks`, `antigravity_hooks` | launch argv and hook config (`antigravity_hooks` builds `.tddy/agy/<session_id>/.agents/hooks.json` for `--protocol antigravity`); the hooks modules are the library part `hooks` (`tddy-agent-backend-hooks`), re-exported here |
| `spawn_env` | `env_non_empty`, `agent_env` (the `spawn-env` part) |
| `session_pointer` | `SESSION_POINTER_FILENAME`, `SESSION_TOOLS_BIN_SUBDIR`, `SESSION_TOOLS_WRAPPER_NAME`, `SessionPointer`, `SessionPointerOwner`, `read_session_pointer_on`, `write_session_tools_wrapper_on`, `render_session_tools_wrapper`, `prepend_path_entry` (the `session-pointer` part, `tddy-agent-backend-session-pointer`, re-exported here) |

## Relationship to `tddy-core`

This code lived in `tddy-core`, which re-exports this crate whole (`pub use tddy_agent_backend::*;`), so
every `tddy_core::…` path it provides still resolves. Write new code against
`tddy_agent_backend` directly.

## Documentation

- [Architecture](docs/architecture.md)
- [Changesets](docs/changesets/) — applied changeset history
- [Code issues](docs/code-issues/) — open analyzer and structural findings
