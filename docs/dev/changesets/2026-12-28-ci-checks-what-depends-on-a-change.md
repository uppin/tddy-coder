# 2026-12-28 — CI checks what depends on a change

**Type:** CI

- **Before**, CI built, linted and tested only the crates the change was in, so a caller in another crate that no
  longer compiled reached `master` unseen. **Now** `changedScope` in `scripts/bazel-affected.ts` selects the reverse
  dependencies too: a target that depends on a changed one, however indirectly, is built, linted and, when it is a
  test, run.
- **The dependents follow from the changed targets, not from the changed files.** A test that only reads a crate's
  files — over the `-cargo-files` group — is no dependent, or every reading test would follow every change. A change
  that is in no program of its package (a test, the docs, a Markdown outside `src/`) has no dependents at all.
- **A non-Rust rule that reads a changed file no Rust target compiles starts the closure:** the rule that generates
  code from a `.proto` does, and what uses the generated code follows, rigs included.
- **The e2e rigs are ordinary dependents of the program they start** — no special case left in the selection;
  `rigsOf` is gone. They are linted with the rest.
- **Still not seen:** a link error in a program no test starts.
