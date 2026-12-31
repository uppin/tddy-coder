# 2026-12-31 — Automations and the semantic index behind apis

**Type:** Refactor

PR #1620 (`#flat-t4` 52) cuts the allowlist rows `P24`, `P124`, `P281` and `P329`. No allowlist row
points to `tddy-automations` or `tddy-semantic-index` any more.

- `packages/tddy-automations/api` also holds `AutomationError`, the engine's `AutomationPorts`,
  `TargetState` and `SessionEvent`, and the ports `HostAutomations` and `AutomationRuns`.
  `AutomationStore` implements the first, `AutomationEngine` the second.
- `packages/tddy-semantic-index/api` is new: the port `SemanticIndexer`, `SessionIndexRequest`,
  `SemanticIndexError` and `SEMANTIC_INDEX_DB_ENV`. `LocalSemanticIndexer` implements it.
- `tddy-daemon` opens the store and installs it and the indexer on the session host
  (`with_automations`, `with_semantic_indexer`). `with_automations_opened` is gone.
- The `local-model` feature of `tddy-daemon` forwards to `tddy-semantic-index/local-model`; the
  forwarding features of `tddy-session-lifecycle` and `tddy-agent-launch` are gone.
- Three automation suites moved from `tddy-daemon-rpc` to its wiring part.

## Decisions

- One install for the store and its engine: `HostAutomations::engine` makes the engine over the
  automations it is called on, so a host cannot hold a store and an engine over another one.
- `tddy-daemon-rpc` still decides when the engine is built: its delivery ports need the handler's
  late-bound launch handle.
- The two default bodies of `AutomationPorts` and `NO_LIFECYCLE_ACTIONS` are gone: an api holds no
  behaviour, and only a test double used them.
- The indexer answers the database's path and the api holds the variable's name, so the api needs no
  function.
- The port takes the filesystem and the tasks per call, so an indexer cannot run over another task
  registry than the start it belongs to.
- A host given no indexer refuses with `NoEmbedder`, naming the builder that installs one.
- `index_session_worktree` stays in `tddy-session-split`; its one caller is over the size limit.
- The three suites moved and were not rewritten over a fake: they pin what the tools and the real
  engine do together.
