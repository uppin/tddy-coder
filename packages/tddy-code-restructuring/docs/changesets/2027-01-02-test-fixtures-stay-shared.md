# 2027-01-02 — A moved test binary keeps reading the module files it declares

**Type:** Fix

`move_test_binary_to_crate` took the test alone, so a suite with `mod support;` no longer compiled in its new
crate. Nothing said so before the compile check at the end, which then undid the move.

- The module files stay where they are, since other suites use them, and the moved test places them with
  `#[path]`. The crates they name become dev-dependencies, and a Bazel destination lists the files.
- A module file the moved test could not read is refused by `check --deep`, with the reason.
- A move that changes a manifest says that it does not write `Cargo.lock`, and how to bring it up to date.
- The walk over a module's files looks for the children of a `#[path]` file beside it, as rustc does. It
  looked in a directory named after the file.

Reference: [test-binary-moves.md](../test-binary-moves.md).
