# 2026-12-28 — CI runs the e2e rigs of a changed program

**Type:** CI

`#e2e-rigs 6/6` ([#1498](https://github.com/uppin/tddy-coder/pull/1498)), on the rigs of
[#1450](https://github.com/uppin/tddy-coder/pull/1450), [#1470](https://github.com/uppin/tddy-coder/pull/1470) and
[#1495](https://github.com/uppin/tddy-coder/pull/1495).

- **Before**, CI linted the tests with the tag `e2e` and ran none of them. **Now** a rig's tests run when the rig changed,
  or when a changed file is part of a program it starts (`scripts/bazel-affected.ts`). A changed `.proto` counts, and so
  does a text in `src/`. Other documentation of a crate and its tests do not.
- **A rig that runs because its program changed is not linted again.** A change that only runs rigs has nothing to lint,
  and Bazel is no longer handed an empty list.
- **The libraries of the program are compiled once,** in the compile job. Each shard that has a rig's test links the program.
- **The tag `e2e` comes from the package:** `e2e_rig = True` on its `tddy_rust_crate`, not a word in the name of the file.
  The dependency guard compares it with the class `e2e_rig`, in both directions
  ([flat-dependencies](../guides/flat-dependencies.md#the-classes)).
- **Still off:** the LiveKit suite of the rigs, which needs a server (tag `external`). For anything but the rigs, a crate
  that depends on a changed one is not selected. Both are rows of the backlog entry
  _CI checks only the changed Rust code_ (2026-12-27), whose row for the tests that need the host lost its end-to-end half.
- **Measured** in the build graph of this change: 78 of 160 crates are part of `tddy-coder`, the program the rigs start.
  By that graph, 66 of the last 120 commits on `master` select everything, and 18 of the other 54 run the rigs. On a development host with 16 cores and a warm build, a change in `tddy-tui` compiled in 17 s, and its 17
  tests, 8 of them the coder rig's, linked and ran in 10 s. The time on a CI runner is not measured.
