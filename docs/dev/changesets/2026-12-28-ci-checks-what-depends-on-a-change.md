# 2026-12-28 — CI checks what depends on a change

**Type:** CI

- **Before**, CI built, linted and tested only the crates a change was in, so a caller in another crate that no longer
  compiled reached `master`. **Now** `changedScope` in `scripts/bazel-affected.ts` also selects every Rust target that
  depends on a changed one, however indirectly. It is built, linted and, when it is a test, run.
- **The dependents follow from the changed targets, not from the changed files.** A test that only reads a crate's
  files is not a dependent. A crate's tests, documentation and Markdown outside `src/` have no dependents.
- **Code generated from a changed file counts:** what uses the code generated from a `.proto` is selected.
- **The e2e rigs are ordinary dependents** of the program they start, and are linted like the others.
- **Still not seen:** a link error in a program no test starts.
