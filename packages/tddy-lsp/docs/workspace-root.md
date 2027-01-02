# Workspace roots (tddy-lsp)

`LspRegistry` keys its servers by `(workspace root, language)`, so which root a path resolves to
decides which running server — and so which tree — answers for it. The product contract is
[Reusable LSP](../../../docs/ft/coder/reusable-lsp.md); this page is how the root is found.

## `api::workspace_root_for_on`

Defined in the [interface](interface.md), and re-exported at `registry`.

It follows `cargo locate-project --workspace`, bounded by the repository. Walking outward from the
target directory:

1. the nearest `Cargo.toml` that declares `[workspace]`, or a `[workspace.*]` table
   (`declares_workspace`, with comments ignored), is the root;
2. otherwise the nearest `Cargo.toml` of any kind is: a package in no workspace is its own root;
3. otherwise the target directory itself is.

**The walk stops at the first directory holding `.git`** — a directory for a checkout, a file for a
linked worktree. So a worktree nested inside another checkout, such as `<main>/.worktrees/<name>`, is
rooted at its own workspace and served its own tree. Without that bound the enclosing checkout's
workspace manifest would win, and every request from the worktree would be answered, checked and
applied against another branch's files.

## `api::workspace_root_within_on` and `RustSupport`

The restructure engine finds a Rust file's root through `RustSupport::workspace_root`
(`tddy-code-restructuring/src/backends/rust/support.rs`), the Cargo rule as a language support
provides it. It calls `workspace_root_within_on(fs, directory, root)`: the same walk, but **bounded by the
run's root** as well as by `.git`, and a directory outside `root` is an error rather than a root
picked for it. `workspace_root_for_on` serves its other callers. Both read the manifests
through the filesystem port their caller hands in.

**An unreadable manifest on the walk is an error** (`LspError::Io`, naming the file), not a manifest
skipped. `tddy-index-daemon` reports it as `FailedPrecondition`; `tddy-lsp-executor`, which resolves
its roots with the same function, as its string error.

## Settings that depend on the root

A `LaunchSpec` serves every root of its language. `LaunchSpec::with_root_settings` gives it a
`RootSettingsSource`: a command run in the root when a server is started there, before the handshake is
timed, whose output is made into that root's `initializationOptions`, with environment variables of its
own. A command that fails refuses the start as `ServerNotStarted`. `LspClient::renew` makes the
settings again for a running server and, when they differ, stops it, waits until its process has ended, and
starts another with them (`registry/renewal.rs`). It returns the fresh server's client, which the registry
then holds and which keeps the old one's request timeout; requests still in flight on the old client fail,
and its `was_replaced` says why. A client reaches its registry weakly, so renewing after the registry is
gone is an error. `LspRegistry::release` drops a server so the next caller starts a fresh one. The crate
knows nothing of any build system.

## Tests

`tests/workspace_root_test.rs` builds each shape on disk: a nested worktree rooted at its own
workspace, a member of that worktree lifted to it, a member crate lifted to the workspace holding
it, no crossing of a `.git` boundary into an enclosing workspace, and a directory with no manifest
rooted at itself.

`tests/bin/fake_lsp.rs` is the deterministic server other crates test against. Besides the document
versions and sync notifications it replays, `tddy/watchedFileChanges` returns the
`workspace/didChangeWatchedFiles` changes a client sent, in arrival order, which is how
`tddy-index-daemon` asserts that it told a warm server what changed on disk. With
`--loads-crate-graph-on-signal <path>` it begins two overlapping `$/progress` phases (`Fetching`,
`Indexing`, each with a message and percentage) under a non-quiescent `experimental/serverStatus`, and
holds the load — answering requests meanwhile — until a file exists at `<path>`, then ends both phases
and reports `quiescent: true`; the test decides when the graph is loaded, so "joined mid-load" and "held
until ready" need no sleeps. Every mode is off unless asked for.

## Related

- [Reusable LSP](../../../docs/ft/coder/reusable-lsp.md) — the registry, targets and idle reaping
- [`tddy-index-daemon`'s warm state](../../tddy-index-daemon/docs/code-index-service.md#warm-state-per-workspace-root)
- [changesets/](./changesets/)
