# 2026-12-26 — The hermetic tests Bazel left out run, and CI no longer skips them

**Type:** Architecture

**Problem.** Some tests needed no host capability but did not run under Bazel: they lacked a declared binary, a
fixture owned by a web package, or had not been tried on the stub git since it learned what they need. Two CI
decisions also skipped Rust checks that a change could break.

**Change.** 17 test files and one skipped unit test are hermetic Bazel targets. Nine of the files had been left out of
Bazel; the other eight already ran and were only still listed as `excluded`.

- **`tddy-web`, `tddy-session-create-web`, `tddy-workqueue-web`**: file-only `BUILD.bazel` packages export what
  `tddy-tool-engine`'s tests read. `//:js-package-manifests` gives `work_queue_vocabulary` the other JavaScript
  packages, without which its "must be absent" half passes on an empty runfiles tree. A package that
  has its own `BUILD.bazel` is outside that glob, so `scripts/bazel-excluded-tests.test.ts` asserts on the
  checkout that the forbidden names are absent.
- **`tddy-subagent-worktree`**: `run_in_conversation_acceptance` lives in the tests-only part
  `whole/wiring-tests`, because it drives the crate with `tddy-tool-engine`'s executor and a deep module may not
  depend on another, even in tests.
- **`tddy-integration-tests`**: three files built repositories at fixed `/tmp` paths that a concurrent run deleted.
  Each test has a temporary directory of its own.
- **`tddy-sandbox-testkit`**: the demo-TUI test starts its binary by an absolute path.
- **`tddy-session-activity`**: a result is compared as JSON, not as text whose key order depends on serde_json's
  features.
- **`scripts/bazel-affected.ts`**: a deletion or `BUILD.bazel` change also selects the readers of files other packages
  read by label. A package that only exports files has no rule, so deleting a fixture selected nothing.
- **`scripts/ci-web-only.ts`**: a path inside a Cargo workspace member is never web. `tddy-desktop/src-tauri` lies in
  a JavaScript package, so a change to the Tauri crate alone skipped every Rust job. The fixtures
  (`RUST_TEST_INPUTS`) and `BUILD.bazel` files of web packages are not web either.

**Left open:** [the runner behaviour test on macOS](../todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md).

Docs: [bazel.md](../guides/bazel.md), [ci.md § Rust inputs inside web packages](../guides/ci.md#rust-inputs-inside-web-packages),
[build/bazel.md](../../ft/build/bazel.md).
