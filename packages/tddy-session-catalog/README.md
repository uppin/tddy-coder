# tddy-session-catalog

The per-session SQLite catalog at `<session_dir>/catalog.db`: one indexed store of everything
listable in a session. That covers the action manifests of
[`tddy-session-store`](../tddy-session-store/README.md) and the `BUILD.yaml` build targets supplied
through the `BuildCatalogProvider` port.

**This crate owns `sqlx`** and, through its `sqlite` feature, a bundled SQLite. It used to live in
`tddy-core`, where every crate depending on the god-crate compiled that C library whether or not
it opened a catalog. Only the crates that actually use the catalog depend on this one.

**It must not depend on `tddy-core`.** Its workspace dependencies are `tddy-session-store` and
`tddy-task`. `packages/tddy-core/tests/session_store_shape.rs` asserts against the edge back.

## Module layout

| Module | Owns |
|---|---|
| `entry` | the entry kinds and their JSON shape, and `project_package` |
| `store` | the pool, the schema, writes and indexed reads |
| `populate` | `PopulateCatalogTask`, the `tddy_task` that scans a session into the store |
| `read` | `SessionCatalog`: open, populate, and block list queries until the populate task is terminal |
| `provider` | the process-global registration of the `BuildCatalogProvider` port |
| `error` | `CatalogError` |

`api/` (`tddy_session_catalog_api`) holds the catalog values and the ports `BuildCatalogProvider`,
`SessionCatalogs` and `BuildTargetListing`, for callers that must not compile SQLite.

Schema, read path and port details: [docs/architecture.md](docs/architecture.md).

## Consumers

There is **no facade at `tddy_core::session_catalog`**, because one would make `tddy-core` depend on
`sqlx` again. `tddy-coder` (worktree-open populate) and
`tddy-daemon` name this crate, in their wiring; `tddy-bsp` (the enriched `BUILD.yaml` provider and
`bsp.BspService`) names only its interface.

Feature: [session-catalog.md](../../docs/ft/coder/session-catalog.md).
