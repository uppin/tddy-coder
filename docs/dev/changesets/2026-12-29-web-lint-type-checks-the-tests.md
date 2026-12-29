# 2026-12-29 — Web lint type-checks the tests of the web packages

**Type:** Fix

- `:types_tests` of a web package runs the TypeScript compiler when it is built. It emits nothing, and a plain build of
  such a `ts_project` skips the compiler: the check is only in the rule's output group `typecheck`. The check
  `Web lint` built these targets and so passed whatever the tests held.
- `_type_check` in `bazel/web.bzl` declares the `ts_project` as `<name>_tsc` and asks for that group through a
  `filegroup` of the target's own name, so every build of the target is the check, on CI and by hand.
- An unbound name in a test file fails `Web lint`, tried by hand. The tests of the 12 packages that have the target
  held no type error.
