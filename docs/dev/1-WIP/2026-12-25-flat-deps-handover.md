# Flat-dependency reclassification and forbidden-edge split: handover (2026-12-25)

Handover from the Claude Code session on the Mac to the udoo Antigravity session. Base: `#1357` at `cfc7ccc56c`
(branch `feature/bazel-rust-3/flat-dependencies-policy`, left unchanged). This branch, `wip/flat-deps-reclassify`, is
cut from it and holds the work in progress. **Nothing here was built or tested** (the operator stopped builds on the
Mac). The only checks were scratch Python over the Cargo graph and the earlier Bazel query output, plus `py_compile` of
`guard_test.py`.

The operator's decisions being carried out:

1. Reclassify the stateful/I-O "libraries" `tddy-fs`, `tddy-task`, `tddy-git-exec`, `tddy-sandbox`, `tddy-stdio`,
   `tddy-session-store`, `tddy-actions`, `tddy-metrics` and `tddy-pty`. Append the new rows after the highest numbers
   and never renumber, because `#1340`–`#1348` cite P/T numbers.
2. Cut the edges no row may hold in a separate split PR (or two, by capability) that lands **before** `#1357`. The order
   is: split PR(s) → `#1357` → the wave-3 rebase.

## Done on this branch

**`tools/flat-dependencies/crates.json`**

- All nine are now `deep_module`. Each note gives the reason, which the code supports:
  - `tddy-fs`: `DiskFs` does the disk I/O, and `AsyncFs` runs it on a blocking pool.
  - `tddy-task`: the mutex-held `TaskRegistry` spawns and cancels tasks.
  - `tddy-git-exec`: reads `TDDY_GIT_BIN` and `PATH`, and builds the git process.
  - `tddy-sandbox`: `Command::new` and the child's pipes.
  - `tddy-stdio`: child process pipes.
  - `tddy-session-store`: reads and writes the session directory through `DiskFs`, and runs actions over `TaskRegistry`.
  - `tddy-actions`: runs processes through `tokio::process`.
  - `tddy-metrics`: a `TcpListener` for `/metrics`, mutex-held counters, and reads of `/proc/{pid}/stat`.
  - `tddy-pty`: `openpty` and mutex-held pumps.
- **`tddy-tui-testkit`: library for tests → wiring node (tests only).** This one is my call and was not in the
  operator's list, so review it. It wraps a real `tddy_service::VirtualTuiSession`, and its only users are `tddy-e2e`
  and `tddy-livekit-compat-tests`, both tests-only wiring nodes. That is the class's own definition ("the testonly
  library that several such test programs share"). It removes 3 of the 11 edges no row may hold without a code change.
  If it is rejected, those 3 go back into split PR 1.
- Class counts are now 94 deep, 11 library, 3 contract, 13 wiring, 8 library for tests and 7 wiring (tests only), 136
  in all.

**`tools/flat-dependencies/allowlist.json` and `MAY_STAY` in `guard_test.py`**

- Appended **P412–P580** (169 rows) after P411 and **T56–T70** (15 rows) after T55, in the same order in both files.
- Existing rows are untouched. A check confirmed all 466 still match a live edge of the same kind.
- `waits_for` on the new rows follows the old crate → PR mapping, which reproduces every existing `waits_for`. 16 of
  the new rows wait.
- New totals: **580 P and 70 T**.
- The generator was `baseline2.py --nine` then `append.py`, in the Mac scratchpad. Recompute from the Bazel query on
  udoo; it should give the same set.

## Not done (half-done)

- **The guide** (`docs/dev/guides/flat-dependencies.md`), the changeset and the PRD of `#1357`, and the PR body still
  carry the old numbers. These need updating:
  - Baseline 411/55 → 580/70.
  - The Classification counts.
  - The "Judgement calls" table: delete it or turn it into Corrections, one entry per crate with the reason above.
  - Corrections: add the nine and `tddy-tui-testkit`.
  - Edges no row may hold: 11 → 20 (below).
  - The Metrics table, measured with the new classes. Changed rows:
    - Deep implementations on the longest chain: 24 → **28**.
    - Longest library chain: 3 → **2** (`tddy-metrics` is no longer a library).
    - Deep fan-in from deep modules: `tddy-fs` 65, `tddy-service` 40, `tddy-core` 39, `tddy-task` 29,
      `tddy-daemon-kernel` 23, `tddy-git-exec` 20.
    - Deep modules with no deep dependency: **5 of 94**.
    - Unchanged: 29 hops, the top-5 fan-in, max direct dependencies 51 (`tddy-session-lifecycle`).
- **The split PR(s)**: no branch, changeset or test written yet. The plan is below.
- `#1357`'s acceptance runs (`guard_test`, `lines_test`, `scripts/flat-dependencies-check.sh`) were **not run** after
  these edits. Expected: `guard_test` stays red on its `NotImplementedError` stub. With the real guard it would list the
  20 edges below until the split PRs land.

## What the reclassification adds: 12 more edges no row may hold

Making the nine deep turns these library / library-for-tests edges into ones no row may hold. The uses were found by
grep:

| Edge | Kind | What is used |
| --- | --- | --- |
| `tddy-graph` → `tddy-fs` | P | `Session::new` builds `AsyncFs::new(Arc::new(DiskFs))`; `with_fs` already exists |
| `tddy-log` → `tddy-fs` | P | global `LOG_FS` defaulting to `DiskFs`, plus `set_log_fs` |
| `tddy-usage` → `tddy-fs` | P | `*_on(fs: &dyn Fs)` functions plus wrappers that pass `&DiskFs` |
| `tddy-workflow` (contract) → `tddy-fs` | P | `artifact_paths` reads files: `*_on(&dyn Fs)` plus `DiskFs` wrappers, `FsKind` |
| `tddy-limits` → `tddy-fs` | T | `tddy_fs::testing::direct_disk_io_in` only |
| `tddy-rpc` → `tddy-metrics` | P | `instrumented.rs`: `DaemonMetrics`, `RpcCall`, `listeners::WEB` |
| `tddy-process-capture` → `tddy-metrics` | P | `process_tree::ProcessTree::walk` |
| `tddy-acp-stub` → `tddy-fs` | P (F→D) | the stub program writes and reads files through `DiskFs` |
| `tddy-test-hosts` → `tddy-actions` | P (F→D) | implements the trait `tddy_actions::tool::ToolHost` |
| `tddy-testing-commons` → `tddy-git-exec` | P (F→D) | `GIT_BIN_ENV` re-export; `git_command()` in `fs::temp_dir_with_git_repo` |
| `tddy-testing-commons` → `tddy-task` | P (F→D) | `wait.rs` uses `TerminalCapture` |
| `tddy-testing-commons` → `tddy-sandbox` | P (F→D) | **no Rust use**: delete the dependency from `Cargo.toml` and `BUILD.bazel` |

So with the `tddy-tui-testkit` correction there are **20 edges** to cut before the guard can pass: 8 of the original
11, plus these 12.

**Open question for the operator.** `tddy-log`, `tddy-graph`, `tddy-usage` and `tddy-process-capture` do I/O too, by
the same test that moved the nine. `tddy-log` also keeps global state.

- **Option A:** reclassify them to deep in `#1357`. That is cheap: they have 2, 2, 8 and 2 production dependents, so
  about 14 more rows. Split PR 2 then cuts only three edges: `tddy-workflow`→fs, `tddy-limits`→fs and
  `tddy-rpc`→metrics.
- **Option B:** keep them as libraries and cut all seven edges in code. The hard one is `tddy-log`: removing its
  `DiskFs` default means every program must call `set_log_fs`, or its log files are silently lost.
- Warning: reclassifying `tddy-rpc` too would cascade to `tddy-connectrpc`, `tddy-tauri-rpc`, `tddy-daemon-extensions`
  and `tddy-room-client`, adding about 81 rows. Don't.

## Plan for the split PRs (two, by capability)

Both branch off `origin/master` and are separate drafts, not a stack.

**Test pins (both PRs).** One stdlib Python test per PR, in a Bazel package of its own so that the two PRs don't
conflict, for example `tools/flat-dependencies-cuts/test_support/` and `tools/flat-dependencies-cuts/libraries/`. Each
reads the from-crate's `Cargo.toml` and `BUILD.bazel`:

- For a **P** edge: the to-crate is absent from `[dependencies]`, `[build-dependencies]` and their `target.*` forms, and
  from the Bazel `deps`, `proc_macro_deps` and `bin_deps`.
- For a **T** edge: the to-crate is absent from every section and attribute, including `dev_deps`, `test_data` and
  `data`.
- For `tddy-usage`, also check that no file under `tests/` joins the path `"tddy-coding-agent-specs"`.
- `bazel/python_test.bzl` is not on master. Add it in each split PR identical, byte for byte, to `#1357`'s version
  (with `deps` and `env`), so the later rebase merges the identical file cleanly.
- The off-Bazel crates (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-model-registry`) are only checked through
  `Cargo.toml` until wave 3.

**One pattern for test support that needs a deep module:** it moves into that module's public `testing` module, behind
a Cargo feature `testing`. That is the `tddy-fs` precedent: `tddy-fs = { features = ["testing"] }`, and under Bazel
the feature is on through `crate_features`. Policy-wise it counts as "the module's own in-memory adapters". Tests of
other deep modules that call it become deep → deep **T** edges. Many of those modules already have a P row on that
module; any new T row is measured when `#1357` rebases onto the split. Because that happens before `#1357` lands, it is
baseline, not a new row. Say so in the PR.

### Split PR 1: tests and test kits follow the rule (13 edges)

1. `tddy-testing-commons` → `tddy-core` (P):
   - `builders.rs`, `assertions.rs`, the `fakes.rs` re-export of `MockBackend`, `fs::write_session_yaml` and
     `remote_target.rs` (which needs only `tddy_core::REMOTE_HOOK_LOG`) move to `tddy_core::testing`.
   - The users rename imports: `a_session_metadata` about 45 uses, `remote_target` 32, and `builders` in
     `tddy-agent-launch`, `tddy-daemon`, `tddy-daemon-rpc`, `tddy-integration-tests`, `tddy-session-activity` and
     `tddy-session-lifecycle`.
   - The alternative, larger and cleaner: move the backend and session value types down to a contract.
2. `tddy-testing-commons` → `tddy-git-exec` (P): `fs::temp_dir_with_git_repo` and the git-stub helpers move to
   `tddy_git_exec::testing`, and the users import `GIT_BIN_ENV` from `tddy_git_exec`.
3. `tddy-testing-commons` → `tddy-task` (P): the `wait.rs` helpers that take `TerminalCapture` move to
   `tddy_task::testing`. The other `wait` helpers (110 uses) stay.
4. `tddy-testing-commons` → `tddy-sandbox` (P): delete the unused dependency.
5. `tddy-test-hosts` → `tddy-actions` (P): `a_tool_host` and its `ToolHost` impl (218 lines) move to
   `tddy_actions::testing`. Its users are `tddy-agent-launch` and `tddy-session-lifecycle`. The `tddy-test-hosts` crate
   is then empty. **Ask before deleting it** (AGENTS.md).
6. `tddy-acp-stub` → `tddy-fs` (P): the stub is a test program, not production code. It uses `std::fs` and drops its
   own `direct_disk_io_in` self-test. State that reason in the changeset.
7. `tddy-session-lifecycle` → `tddy-test-hosts` (P):
   - `src/lib.rs:135` has `pub mod test_util`, compiled into production, and `tddy-daemon` and
     `tddy-desktop/src-tauri` tests use it.
   - `tddy-test-hosts` is in `[dependencies]` (`Cargo.toml:131`).
   - With step 5, `test_util` calls `tddy_actions::testing::a_tool_host`, and the dependency on `tddy-test-hosts` goes.
   - Gate `test_util` behind a `testing` feature that the users' dev-dependencies turn on.
   - The unit tests in `src/` (`headless_tests.rs`, `stack_child_spawn_agent_tests.rs`) use the same path.
8. `tddy-model-registry` → `tddy-daemon` (T): only `model_registry_service_acceptance.rs` uses it (`a_config_allowing`,
   `DaemonConfig::load`). Move those tests to `packages/tddy-daemon/tests/`, since a wiring node's tests may depend on
   anything.
9. `tddy-daemon-rpc` → `tddy-room-testkit` (T): move `tests/session_room_exec_tool_acceptance.rs` to
   `packages/tddy-room-testkit/tests/`, and add `tddy-daemon-rpc` to room-testkit's dev-dependencies.
10. `tddy-sandbox-darwin` → `tddy-sandbox-testkit` (T): move `tests/sandbox_runner_behavior_acceptance.rs` to
    `packages/tddy-sandbox-testkit/tests/`. Sandbox-testkit already depends on sandbox-darwin.
11. `tddy-vm` → `tddy-vm-testkit` (T): move `cloud_init_acceptance.rs`, `bake_provisioning_acceptance.rs`,
    `vm_library_acceptance.rs` and `tests/common/` to `packages/tddy-vm-testkit/tests/`. Vm-testkit already depends on
    `tddy-vm`. **Update `./vm-tests`**, whose suite list names these tests.
12. `tddy-connectrpc` → `tddy-service` (T): move `tests/acceptance.rs` into `packages/tddy-service/tests/`, and add
    connectrpc to service's dev-dependencies. That is deep → library, which is allowed.
13. `tddy-usage` → `tddy-coding-agent-specs` (T, data):
    - The cause is `BUILD.bazel` `test_data = ["//packages/tddy-coding-agent-specs:specs"]` plus `tests/support/mod.rs`
      joining `../tddy-coding-agent-specs`.
    - Move the binding tests that parse the shipped specs into `packages/tddy-coding-agent-specs/tests/`. Specs already
      depends on usage, which is deep → library and allowed.

If the `tddy-tui-testkit` correction is rejected, add three steps here: `tddy-tui-testkit` → `tddy-service` (P), → `tddy-core`
and → `tddy-workflow-recipes` (T, all in `tests/virtual_tui.rs`).

### Split PR 2: libraries do no I/O (7 edges, or 3 under option A)

1. `tddy-limits` → `tddy-fs` (T):
   - `tddy_fs::testing` (`direct_disk_io_in`, `production_code_in`) moves to a new library-for-tests crate, for example
     `tddy-fs-testing`.
   - 84 crates use it, so the import rename is mechanical and scripted.
   - `tddy-fs` cannot keep a re-export, because a deep module may not depend on a testonly crate.
   - Also update the guide line that cites `tddy_fs::testing::production_code_in`.
2. `tddy-workflow` → `tddy-fs` (P): a contract holds no behaviour. The file-reading functions of `artifact_paths` move
   to `tddy-session-store` (deep, which already depends on workflow). The path-layout functions stay.
3. `tddy-rpc` → `tddy-metrics` (P):
   - Invert it: a `RpcCallRecorder` trait plus `RpcCall` and the listener names go in `tddy-rpc`.
   - `DaemonMetrics` implements the trait in `tddy-metrics`, which is deep → library and allowed.
   - The wiring passes `Arc<DaemonMetrics>` to `InstrumentedRpcService`.
4. Option B only:
   - `tddy-graph`: only `with_fs` remains.
   - `tddy-usage`: drop the `DiskFs` wrappers.
   - `tddy-log`: the `LOG_FS` default needs a decision.
   - `tddy-process-capture`: `ProcessTree::walk` moves, or the crate is reclassified.
   - Each one needs the `Fs` port in a contract crate, for example `tddy-fs-port` (`Fs`, `FsKind`, metadata,
     `AsyncFs`), re-exported by `tddy-fs`.

**For each PR description:** each pin test is **not run locally**. Write exactly what to run:

```sh
bazel test //tools/flat-dependencies-cuts/<pkg>:<name>_test
```

It should fail with one assertion per edge, naming the from-crate, the to-crate and the section. The udoo planner or CI
checks that it fails for the right reason. Record the metrics before and after, as the guide asks.

## Test-only and testkit findings

- Of the original 11, eight are test-side. Three test kits that build real modules are wiring (tests only):
  `tddy-room-testkit`, `tddy-sandbox-testkit` and `tddy-vm-testkit`. Deep-module tests that use them must move into the
  testkit's own `tests/`, which is allowed because wiring may depend on anything.
- `tddy-testing-commons` is used by 43 crates, most of them deep. Only `assertions`, `builders`, `fakes`, `fs` (one
  function) and `remote_target` touch `tddy-core` (or `SessionMetadata` from `tddy-changeset`, re-exported by core).
- `tddy-session-lifecycle` ships `pub mod test_util` in production. It is the only production → testonly edge.
- Under Bazel, Cargo features are unified (`crate_features`), so a `testing` feature is compiled into the production
  target. The guard cannot tell a `testing` module apart. That is acceptable for the precedent, and it is why the pins
  check the edges, not the features.
- The scratch graph flags `tddy-e2e` → `tddy-livekit-testkit` and → `tddy-tui-testkit` as "production → library for
  tests" only because `tddy-e2e` is off Bazel and all its Cargo dependencies read as P. Once `#1344` marks it `testonly`
  they are test-only, so they are not real violations.
