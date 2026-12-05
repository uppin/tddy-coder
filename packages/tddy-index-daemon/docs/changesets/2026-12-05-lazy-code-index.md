# 2026-12-05 — Language servers start on first use

**Type:** Fix

- `languages_served_at(root, supports)` names the languages a root's warm starts servers for: rust-analyzer
  alone for a Rust workspace, an extension-only tree's own languages, otherwise none.
- `Warm` starts exactly those servers, and refuses a root with none (`FAILED_PRECONDITION`).
- `servers_for_a_run` starts rust-analyzer only for a plan that names a `.rs` file.
- `index/reaping.rs`: the service reaps idle language servers every `min(60 s, idle limit)`; before each tick
  it marks busy roots (an operation holds the queue, or the graph is still loading) used. A reaped root reads
  `IDLE`; its next use loads it again. `main.rs` sets the production limit to 600 s.
- `./run-index-daemon` does not warm by default; `--warm` opts in.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
