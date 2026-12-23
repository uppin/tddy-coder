# 2026-12-23 — Bazel: the crate sweep

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 20/20 (`crate-sweep`, #1336, stack #1322, on `feature/bazel-rust-2/zed-cmake`)

- **Three test files the crate stack left out run on Bazel**, after their causes were found. The two production fixes live in #1337 (`fix/wasmtime-mach-ports-and-shim-date`, standalone, on master) and reach this stack through master:
  `tddy-zed-extensions`' `language_server_acceptance` aborted the process on macOS (wasmtime's Mach-port handler thread, interrupted by a signal; fixed by `macos_use_mach_ports(false)`), and `tddy-host-roster`'s and `tddy-agent-launch`'s `send` tests got invalid JSON from a shim that used GNU `date +%s%3N`. Until #1337 is under this stack, those three targets fail or flake.
- **`tddy-index-daemon`'s two plan-apply files stay out with a proven cause:** the apply's compile gate runs `cargo check` by name and a Bazel test's `PATH` has no `cargo` (they pass with `cargo`'s directory and `HOME` in the test env). Its TODO names the two ways forward, the hermetic one being a `cargo` from rules_rust.
- **Backlog:** `2026-12-22-bazel-tests-tddy-zed-extensions.md` and `…-tddy-host-roster.md` are deleted; the `tddy-agent-launch` and `tddy-index-daemon` records are narrowed.
- Lesson 56 in `.agents/skills/migration-to-bazel/SKILL.md`; acceptance list `bazel/acceptance/crate-sweep.txt`.
