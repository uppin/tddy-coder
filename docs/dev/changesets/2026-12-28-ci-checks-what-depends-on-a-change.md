# 2026-12-28 — CI builds and tests what depends on a change

**Type:** CI

- **Before**, CI built and tested only the crates a change was in, so a caller in another crate that no longer compiled
  reached `master`. **Now** `changedScope` in `scripts/bazel-affected.ts` also selects every Rust target that depends on
  a changed one, however indirectly. It is built and, when it is a test, run.
- **The lint does not follow the dependents** (operator decision): it reads the changed targets only, as before.
- **Programs, and tests that need the host, are linked in the test jobs** when they depend on a change
  (`scripts/bazel-changed.ts test`). No test run and no lint would show that they still compile.
- **The dependents follow from the changed targets, not from the changed files.** A test that only reads a crate's
  files is not a dependent. A crate's tests, documentation and Markdown outside `src/` have no dependents.
- **Code generated from a changed file counts:** what uses the code generated from a `.proto` is selected.
- **The e2e rigs are ordinary dependents** of the program they start.
- **Measured** on a change with 501 dependent tests, the median of the last 120 merges that grow: 17 minutes from the
  first job to the last, 434 s of it to compile. A small change without dependents took about 7 minutes, a full run 24.
