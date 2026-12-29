# 2026-12-29 — The lint's scan of the workspace starts no program for each crate

**Type:** Fix

- `scripts/bazel-lint.sh` lists the crate roots, and the Rust files no Bazel target declares, in one pass over the
  `BUILD.bazel` files. It started about 750 processes for the 187 members, 2.9 s on a busy host; it starts 10, 0.2 s.
  What it lists is the same.
- The stand-in for Bazel in the script tests (`scripts/fixtures/fake-bazel.ts`) answers a call with one process for all
  its answers instead of two for each.
- `scripts/bazel-lint.test.ts` stays within its 30 s limit on a busy host: its slowest test took 11 s at a load of 31 and
  takes 2.7 s at a load of 41. A test requires that the scan of 20 crates starts as many programs as the scan of one.
- The guard for a binary's tests follows the modules of the binary, not only its own file.
