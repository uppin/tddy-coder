# 2026-12-25 — build(bazel): stage tddy-askpass and tddy-tools for agent-launch's real_git_interop

**Type:** Bug fix (Bazel test wiring)
**Branch:** `fix/bazel-agent-launch-askpass-bin` (base `master`)

`tddy-agent-launch`'s `test-real_git_interop` failed in #1362's Linux CI with
"…/tddy-askpass is not built" (both tests, in `tddy-workspace-bins`). The test
finds `tddy-askpass` and `tddy-tools` with `workspace_bin`, which looks in one
directory; the crate declared neither binary.

## Change

- `packages/tddy-agent-launch/BUILD.bazel`: `test_bins` for both binaries and
  `stage_test_bins = True` (#1341's mechanism, lesson 72): the staged
  `tddy-agent-launch-test-bin-dir` holds `tddy-askpass` and `tddy-tools`
  symlinks under their binary names, and `TDDY_WORKSPACE_BIN_DIR` names it.
  No test is skipped, excluded or tagged non-hermetic: the suite's `sshd`,
  `ssh-keygen` and `ssh-agent` come from the sandbox's `/usr/bin`, as the
  sibling ssh suites in this crate already rely on.
- `.agents/skills/migration-to-bazel/SKILL.md`: lesson 81 — the staging's
  first consumer outside its home crate, and the gcc-host limit below.

## Checked

- Linux arm64 (this board), Bazel only: the wiring analyses and
  `tddy-askpass` builds; the target itself cannot build here because
  `tddy-tools-cli`'s graph reaches `webrtc-sys`, whose build script requires
  clang >= 21 and this host's auto-detected C toolchain is gcc (the repo
  assumes a clang host toolchain — `MODULE.bazel`). Every `tddy-agent-launch`
  test target therefore fails to build on this board at that one build
  script; that is a property of the board, recorded as lesson 81. The full
  run is verified by CI, whose Bazel job builds on a clang host.
- `bazel/acceptance/agent-launch.txt` on this board: everything that does
  not stage `tddy-tools` passes (57 tests); the 51 build failures are all
  the webrtc/gcc cause above. One unrelated failure,
  `tddy-cli-sessions:test-pty_terminal_service_snapshot`, passes 5/5 when
  run alone and is a load flake in another crate, untouched here.
- Cargo not run locally; CI verifies the cargo side.
