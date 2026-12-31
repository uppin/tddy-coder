# tddy-index-daemon

A warm rust-analyzer index, served as `code_index.CodeIndexService` over gRPC and stdio — or one
operation run in process and then exit.

Serves the protocol `tddy-index-daemon-interface` owns, at the coordinate that crate publishes. Twenty-one RPCs covering the
plan-driven restructuring operations (`tddy-code-restructuring`), the analysis operations
(`tddy-code-analysis`), code navigation (`Definition`, `References`, `Hover`) and a root's index
progress (`Warm`, `WatchRoot`), each request naming the `workspace_root` it acts on so one process serves
several worktrees.

```bash
tddy-index-daemon restructure check --workspace-root . plan.jsonl   # run once, exit(0|1)
tddy-index-daemon --grpc-uds /run/tddy/index.sock                   # serve, stay alive
tddy-index-daemon --grpc 127.0.0.1:7777 --stdio                     # both, one warm index
```

A transport argument selects the serving lifetime; its absence selects single-shot. Neither a
subcommand nor a transport is an error rather than a default.

- **Plan store**: the daemon keeps one per root. `LoadPlans`, `UnloadPlans` and `ListPlans` manage it;
  `Check`, `Apply` and `PlanStatus` run the loaded plan, refresh its pending operations after each
  operation and write it back, and every dirty plan is flushed on `SIGTERM`/`^C` and at single-shot exit.
- **Live plans**: after each operation the daemon folds it into every *other* loaded plan of the root,
  and when files change underneath it (`plan_upkeep.rs`, fed by `tree_changes.rs`) it re-resolves the
  loaded plans' item anchors in them. A stale operation is reported by `ListPlans` and `PlanStatus` (proto
  `StaleOp`) and refused by `Apply`; plans nobody loaded are never touched.
- **Snapshot**: `Snapshot` rewrites a plan's snapshot header and, for a plan with item anchors,
  re-resolves them on the root's warm index (a plan with none is hashed without a server);
  `tddy-tools restructure snapshot` routes an item-anchored plan here when `TDDY_INDEX_SOCKET` is set.
- **Transactional groups**: `Apply` gates each plan group at its end and rolls it back exactly when it
  does not compile; a group's `OperationApplied` events (field `group`) are sent only once it is kept.
- **Verify**: `Verify` holds the working tree against a git ref statement by statement.
  `VerifyRequest.retargets` (repeated, `OLD=NEW`) carries the `impl` retargets the author declares, so
  the comparison accounts for them; `tddy-tools restructure verify --retarget` fills it.
  `VerifyRequest.rebinds` (repeated, `NAME`) carries the `self` rebinds the author declares
  (`read_fields_through`); `--rebind` fills it.
- **Navigation**: `Definition`, `References` and `Hover` answer from the root's warm rust-analyzer in
  the service's one-based byte coordinates, each with the index `state` it was given in (`LOADING` /
  `READY`). Locations come back relative to the root, or absolute and marked `outside_root`. Rust sources
  only; any other file is refused.
- **Root progress**: each root's rust-analyzer progress is folded from its first notification for the
  server's whole life (`graph.rs`). `WatchRoot` follows it without ever starting a server (`IDLE` /
  `LOADING` / `READY` / `FAILED`, with every running phase); `Warm` starts the server and follows it until
  the crate graph is loaded. `is_rust_workspace` (a `Cargo.toml` at the root, or a `MODULE.bazel` there
  that depends on rules_rust) is the crate's one test of what Rust it can serve.
- **Contract, warm-state model and refusal classes**:
  [`docs/code-index-service.md`](docs/code-index-service.md)
- **Product documentation**:
  [`docs/ft/coder/warm-code-intelligence-daemon.md`](../../docs/ft/coder/warm-code-intelligence-daemon.md)
- **Running it**: `./run-index-daemon` at the repo root starts or reuses one per checkout and prints
  `export TDDY_INDEX_SOCKET=…`. It launches the daemon with the dev shell's **whole** environment
  (not only its `PATH`), because rust-analyzer builds every build script and proc macro in it, and
  with a temporary directory that outlives the shell that started it. `TDDY_INDEX_DAEMON_BIN` runs a
  prebuilt daemon instead (nothing is built; a path that is not executable is an error). The script
  leaves the crate graph unloaded — the index loads on first use — unless asked with `--warm`, which
  warms its checkout once the daemon answers by running `tddy-tools restructure warm` (the one beside
  the daemon binary); `--no-warm` is accepted as the default's spelling. The daemon lets a language
  server go after 10 minutes unused (checked every `min(60 s, idle limit)`), and the root's next use
  loads it again
