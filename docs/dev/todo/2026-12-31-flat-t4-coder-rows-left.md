# `tddy-coder` still names nine implementations it may not

**Status:** Open
**Recorded:** 2026-12-31, PR #1627 (`#flat-t4` 54, first slice)

Each item is one PR; those that edit `run.rs` land one at a time. All extend `RunEngines` and
`packages/tddy-coder-cli/src/engines.rs`.

- **coder-rpc-surface** (`P79`, `P80`): the gRPC, web and LiveKit entries that `run_daemon` and
  `run_full_workflow_tui` build from `tddy-service`, and the OAuth provider of `web_serving.rs`, behind a
  surface port the wiring implements. The largest; split off `P79` if it grows. The proto uses only need
  `tddy-service-interface`.
- **coder-tui** (`P84`): a `VirtualTuis` factory (the trait is in `tddy-tui/api`) and ports for the event
  loop and `disable_raw_mode`. After coder-rpc-surface, which moves two of its three users.
- **coder-terminal-rpc** (`P82`), needs PR #1622: build the terminal session entry in the wiring and
  inject it.
- **coder-agent-specs** (`P76`): the values are in the api since PR #1618; the registry load and the
  renderers need a port. Suites move.
- **coder-recipes** (`P85`): a recipe resolver port, the same one the recipes work needs elsewhere.
- **coder-acp-mapping** (`P68`, and `P4` `tddy-acp` -> `tddy-core`), needs PR #1625: `mapping.rs` moves
  into `tddy-coder` and `tddy-acp` is deleted.
- **coder-off-core** (`P77`), last: every `tddy_core::` path names its owner.
- **`T37`** (`tddy-spawn` -> `tddy-coder`): waits for the spawning change. One test parses the spawned
  child's configuration as `tddy_coder::config::Config`.
