# 2026-12-07 — The `#bounds` sweep 1 of 3: the six deferred oversized files split

**Type:** Refactor · PR [#1172](https://github.com/uppin/tddy-coder/pull/1172)

The `#bounds` sweep's first PR splits the oversized files the sweep deferred, all by the restructure
engine (`tddy-tools restructure`, item anchors, `check --deep` before every plan, `verify --against
HEAD` after each). Every moved line came from the engine; the only hand edits are three marked
build fixes after moves (two unused-import removals the move's import pass left, and one trait
visibility the engine's widening pass missed). No behaviour changed.

| Package | File | Before → after (production lines) | New module |
|---|---|---|---|
| tddy-remote-shell | `src/coder.rs` | 549 → 385 | `coder/remote_shell.rs` (171) — the `impl RemoteShell for CoderShell` |
| tddy-agent-launch | `src/log_follower.rs` | 536 → 403 | `log_follower/offset.rs` (144) — offset persistence: `remove_if_present_on`, `FollowOffset` with both impls, `write_atomically` |
| tddy-cli-sessions | `src/cli_session_manager/tmux_reattach.rs` | 534 → 442 | `tmux_reattach/main_exit.rs` (103) — `impl TmuxRun`, `classify_ended_main`, `MainExit`, `classify_main_exit` |
| tddy-daemon | `src/runtime/mount.rs` | 514 → 387 | `runtime/mount/workspace_roots.rs` (138) — the five private workspace-root/runner free functions |
| tddy-metrics | `src/lib.rs` | 717 → 435 | `labels.rs` (212) and `limits.rs` (99) |
| tddy-desktop | `src-tauri/src/lib.rs` | 510 → 372 | `daemon_host.rs` (150) — `start_daemon`, `exit_on_sigterm`, `stop_daemon` |

Callers keep their paths: the trait impl moves with no caller churn; `FollowOffset` and the
main-exit items keep a `pub use` facade for the callers outside their crate (`tddy-agent-launch`
reads the tmux main-exit types across the crate boundary); everything else is re-pointed within its
crate. Visibility widened only as far as the splits forced: four mount helpers to `pub(super)`, the
metrics label/counter/gauge helpers and `encode_limits` to `pub(crate)`, and `labels::LabelPairs`
to `pub(crate)` by hand (the engine widened `Counted`/`SeenGauge` but not their bounding trait,
which `clippy -D warnings` rejects as `private_bounds`).

**The sixth file, the Tddy Desktop `lib.rs`, split around one refusal**: the engine refused to
anchor the two `this_process_os_user` variants under `#[cfg(unix)]`/`#[cfg(not(unix))]` — the item
path is ambiguous, the `#N` disambiguator exists only for impl blocks, and `anchors --at` resolves
by name before it reads a range — so the pair stays in `lib.rs` by the operator's decision, and the
three unambiguous daemon-hosting items (`start_daemon`, `exit_on_sigterm`, `stop_daemon`) moved
into `daemon_host.rs`, landing the file under the budget anyway. The engine limitation is recorded
in `docs/dev/todo/2026-12-07-restructure-cannot-anchor-same-named-cfg-paired-items.md`.

Validation: the failing-test set is empty on every touched package before and after, by name
(`tddy-remote-shell` 90, `tddy-agent-launch` 653, `tddy-cli-sessions` 123, `tddy-metrics` 24;
`tddy-desktop` `cargo check --all-targets` plus its `--lib` suite 55/0; `tddy-daemon`
`cargo check --tests` clean — its test suites run on CI only, per the build-slot rules). `cargo
fmt --check` and scoped clippy `-D warnings` clean; the comment-line multiset across the touched
sources lost nothing; every statement accounted for at every step. A disk event (the volume filled
at 100%) interrupted the first after-run; `target/` was removed per the operator's rule and the
gate re-run scoped per the operator.

Per-package accounts: [tddy-remote-shell](../../../packages/tddy-remote-shell/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md),
[tddy-agent-launch](../../../packages/tddy-agent-launch/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md),
[tddy-cli-sessions](../../../packages/tddy-cli-sessions/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md),
[tddy-daemon](../../../packages/tddy-daemon/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md),
[tddy-metrics](../../../packages/tddy-metrics/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md),
[tddy-desktop](../../../packages/tddy-desktop/docs/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
