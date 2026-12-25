# 2026-12-25 — Bazel: run the macOS seatbelt tests as separate non-hermetic targets

**Type:** Feature (build infrastructure)

PR #1355. `nonhermetic_tag = "seatbelt"` (the mechanism of lesson 66) gives the tests that apply a macOS seatbelt profile of
their own a `nonhermetic-test-<stem>` target each, tagged `external`, `no-sandbox`, `nonhermetic` and `seatbelt`. macOS refuses a
second profile inside Bazel's darwin-sandbox, so they run unsandboxed against the host's `/usr/bin/sandbox-exec`: `.bazelrc`
gains `test:seatbelt --test_tag_filters=seatbelt`, and `scripts/bazel-acceptance.sh` runs a `nonhermetic-test seatbelt <label>`
entry itself on macOS, in a separate `bazel test --config=seatbelt` after the hermetic run (built, not run, elsewhere).

Moved from `excluded` to the new kind: `tddy-sandbox-darwin`'s `profile_loopback_validity` and `seatbelt_confinement_acceptance`,
and `tddy-daemon-sandbox`'s `hermetic_build_action_acceptance`; `tddy-demo-tui` is now a `test_bins` entry of `tddy-sandbox-darwin`.
Five files stay `excluded` because they fail outside Bazel's sandbox too (probed with `--config=seatbelt`), so nesting is not
their cause; their TODOs now say what each needs: `sandbox_runner_behavior_acceptance`, `sandbox_runner_spawn_smoke`,
`action_sandbox_acceptance`, `declared_tools_workspace_jail_acceptance`, `sandbox_runner_stdio_acceptance`.
`sandbox_session_stdio_acceptance` and `tddy-sandbox-app`'s `sandboxed_codebase_seatbelt_acceptance` were not probed (both need
`tddy-tools` on Bazel).

Evidence: `bazel/acceptance/sandbox-runner.txt` and `session-crates.txt` pass on macOS (182 hermetic tests, then the three
`nonhermetic-test seatbelt` targets under `--config=seatbelt`, run by the runner itself: 3 of 3). `scripts/bazel-acceptance.sh --all`
ran 1233 test targets: 1232 pass and `//packages/tddy-coder:test-presenter_integration` fails (4 of 21: `git command: NotFound` /
`TDDY_GIT_BIN` worktree creation). It fails identically on a master-based worktree that does not carry this change, so it is
pre-existing on master and not from this PR; `--all` therefore exits 3 on this host until it is fixed.

Backlog entries narrowed: `2026-12-22-bazel-tests-tddy-sandbox-darwin`, `2026-12-22-bazel-tests-tddy-daemon-sandbox`.
Lesson: `.agents/skills/migration-to-bazel/SKILL.md` lesson 69 (lessons 67 and 68 are #1362's). Guide: `docs/dev/guides/bazel.md`
§ Non-hermetic tests.
