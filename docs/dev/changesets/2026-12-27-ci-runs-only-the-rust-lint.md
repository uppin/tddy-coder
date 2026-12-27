# 2026-12-27 — CI runs only `Rust lint`, over the changed targets

- **Operator decision.** Pull requests and pushes to `master` run one real check, `Rust lint`. The Rust tests, the
  builds, the web, Storybook, generated-code and LiveKit checks stay in their workflows and run only in a manual run
  with `disabled_checks` set. The snapshot is no longer published after a push.
- `Rust tests` and `Rust build` are placeholders that pass at once and warn that nothing ran: the ruleset requires
  their names.
- **The lint covers the changed targets.** `scripts/bazel-affected.ts --lint-out` names the Rust targets whose
  sources a change touches, and `scripts/bazel-lint.sh --targets-from` lints them. A change to the Bazel module, its
  flags, `bazel/`, the root manifests or the lint itself lints everything. What depends on a changed target is not
  linted, so a broken caller is not seen.
- Each check comes back in its own PR: [the plan](../todo/2026-12-27-ci-runs-only-the-changed-rust-code.md).
