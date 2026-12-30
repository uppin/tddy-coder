# tddy-session-store architecture

## Overview

Session storage on disk: the workflow error type, the session-directory layout and the files a
session directory holds. The values and ports of declarative session actions are in its interface. Nothing here knows about the workflow engine, the backends or the
presenter. The session-aware layer that reads a changeset sits above it, in
[`tddy-session-actions`](../../tddy-session-actions/docs/architecture.md), and
[`tddy-core`](../../tddy-core/docs/architecture.md) re-exports this crate's modules at their old
paths with `pub use tddy_session_store::<module>::*;`.

### The interface (`api/`)

The crate's contract lives beside it in `api/`, built as its own crate `tddy_session_store_api`
(`tddy_rust_api` in Bazel, target `api:api`): the error types every layer of the workflow reports
through, the on-disk session-directory layout, and the value types a declarative session action
names in its manifest, discovery result and invocation summary, with the two ports over them:
**`ActionSummaryLister`** (list) and its subtrait **`SessionActionEngine`** (list and invoke). The interface holds only value
types, port traits and path shapes — no I/O, no engine — and depends on nothing but `tddy-workflow` and the
third-party crates it names. This implementation depends on the interface and re-exports it
(`pub use tddy_session_store_api::api;`), so every old path keeps resolving.

A deep module that needs only the errors, the layout or the action values depends on `api:api`,
never on this crate — that is the edge the flat-dependency rule permits. The session-directory
creators (`create_session_dir_{in,under,with_id}_on`) moved to
[`tddy-changeset`](../../tddy-changeset/docs/architecture.md), which the CLI, the daemon and the
RPC layer reach through it or through the `tddy-core` facade.

### Dependency rule

The crate's only workspace dependencies are these two. None of them depends on `tddy-core`, so
none can close a cycle:

| Crate | Why |
|---|---|
| `tddy-workflow` | `ClarificationQuestion`, for `WorkflowError`'s clarification variant, and the session artifact layout `output` writes into |
| `tddy-fs` | the filesystem port every disk read and write goes through |

`packages/tddy-core/tests/session_store_shape.rs` pins this. It parses the declared dependency
tables into crate names, handling dotted keys, `[dependencies.<name>]` headers, `package =` renames,
`target.*` tables and comments, and matches **exact** names against its allowlist (these two, and `tddy-fs-testing` for tests).
Exact matching matters because a prefix match on `tddy-workflow` would also admit
`tddy-workflow-recipes`, which depends on `tddy-core`. The suite also asserts that no allowlisted
crate reaches `tddy-core`, whether directly or through another workspace crate.

### Who builds on it

- **`tddy_core::{error, output}`** are pure glob facades (`error` and the path layout of `output`
  reach through the interface; the creators of `output` come from `tddy-changeset`).
- **[`tddy-session-actions`](../../tddy-session-actions/docs/architecture.md)** holds the
  session-action engine over the interface's values and implements its ports. It depends on the
  interface alone. `tddy-toolcall` reaches that engine through `SessionActionEngine`.

New code should name `tddy_session_store::…` directly.

## Modules

Every function here that touches disk takes the filesystem port (`tddy_fs_contract::Fs`) from its
caller; the crate builds no filesystem of its own.

### Atomic file writes

The single way session and daemon state reaches disk is the filesystem port's atomic write
(`tddy_fs_contract::Fs::write_atomic`; the free functions below are that write on `tddy-fs`'s
`DiskFs`). This crate takes the port from its caller and neither implements nor re-exports the
write: it has no `atomic_file` module. `std::fs::write` opens the target with
`O_TRUNC`, discarding the previous contents before the first replacement byte lands. A write that
fails part-way (`ENOSPC` mid-write, or at writeback after a short `write`) therefore leaves a
**truncated or empty** file where the state used to be. A 0-byte `.session.yaml` does not read as
"write failed". It reads as "not a session", so the daemon and `tddy-web` drop a session whose agent
process is still running and healthy.

- **write_atomic(path, contents)**: writes a **per-call** swap file beside the target
  (`.<basename>.<pid>.<uuid>.swap`), then `write_all` + `sync_all`. It carries over an existing
  target's permission bits, `rename`s over the target, then best-effort `fsync`s the directory.
  Missing parent directories are created. Any failure is cleaned up and reported with the target
  untouched. The swap file is created exclusively, so a path this call did not create is never
  opened or removed. The swap name is per-call because two concurrent writers sharing one fixed
  scratch name can publish each other's half-written bytes.
- **write_atomic_with_mode(path, contents, mode)**: the same, with the replacement's Unix
  permission bits fixed by the caller and applied when the swap file is created. `write_atomic`
  can only carry over bits that already exist, so a **first** write lands at the process umask.
  Secrets use this variant so their bytes are never on disk at a wider mode, not even briefly.
  `tddy-daemon-auth`'s signing key, `tddy-screen-sharing`'s vault and the credential vaults write
  through it, the vaults at fixed mode `0600` through the port.
  On platforms without Unix permissions it behaves as `write_atomic`.
- **write_atomic_labelled(path, contents)**: `write_atomic` with the target path folded into the
  error string, since a bare `ENOSPC` names no file.

A caller that holds a `tddy-fs` dependency names `tddy_fs::write_atomic*`. In this crate
`output/writer.rs` writes through the port handed to it.

### Session directories (`output`)

The on-disk layout and its values are the interface's (`api/output.rs`): `SESSIONS_SUBDIR`,
`slugify_directory_name`, `plan_artifacts_root`, `default_tddy_data_dir(_for)`. The creators of a
session directory live in `tddy-changeset` (`session_dir.rs`) — a path join and a `create_dir_all`
through the port, which a caller that needs only a directory takes without this crate. What this
module still owns is the files inside the directory. Structured-response parsing and the TDD
artifact writers live in `tddy-workflow-recipes`, not here.

- **`{base}/sessions/{id}/`** (`SESSIONS_SUBDIR` = `sessions`) is the unified layout; the creators
  with that contract are `tddy-changeset`'s (`create_session_dir_with_id_on`, `…_in_on` with a
  fresh UUIDv7, `…_under_on` kept for call sites that once treated `base` as the sessions folder).
- **default_tddy_data_dir** / **default_tddy_data_dir_for(debug)** (interface): the profile-aware
  data-dir default. A debug build uses the repo-local `tmp/.tddy`, and a release build returns
  `None`, so callers resolve the per-user `$HOME/.tddy`.
- **write_session_file_on** / **read_session_file_on** (`.session`), **write_impl_session_file_on** /
  **read_impl_session_file_on** (`.impl-session`): the session's recorded backend session ids,
  written through the port's atomic write.
- **plan_artifacts_root(session_dir)**: `<session_dir>/artifacts/`, delegating to
  `tddy_workflow::session_artifacts_root`.
- **inject_cross_references_on(fs, content, session_dir, self_name)**: appends a "Related Documents"
  section linking the directory's other `.md` files.
- **slugify_directory_name**: `YYYY-MM-DD-<slug>` directory names.

The session tree itself is described in
[session-layout.md](../../../docs/ft/coder/session-layout.md).

## Tests

The in-module unit tests moved with the code (`output/mod.rs`, `output/writer.rs`); the session-directory layout's test moved with the
creators to `tddy-changeset::session_dir`, and `tests/fs_port.rs` builds its session directory
through the port directly. The crate's dependency shape is pinned by
**`tddy-core/tests/session_store_shape.rs`**.
