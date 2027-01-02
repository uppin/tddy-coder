# `tddy-coder` still names implementations it may not

**Status:** Open
**Recorded:** 2026-12-31, PR #1627 (`#flat-t4` 54, first slice)

Each item is one PR; those that edit `run.rs` land one at a time. All extend `RunEngines` and
`packages/tddy-coder-cli/src/engines.rs`.

- **coder-agent-specs** (`P76`): the values are in the api since PR #1618; the registry load and the
  renderers need a port. Suites move.
- **coder-off-core** (`P77`), last: every `tddy_core::` path names its owner.
- **`T37`** (`tddy-spawn` -> `tddy-coder`): waits for the spawning change. One test parses the spawned
  child's configuration as `tddy_coder::config::Config`.
