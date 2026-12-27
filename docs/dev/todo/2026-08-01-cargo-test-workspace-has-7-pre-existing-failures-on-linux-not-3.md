# 2026-08-01 — the workspace test run's pre-existing failures

**Category:** Known failing test
**Source:** session-attach-ui wrap, 2026-08-01

A full workspace test run on 2026-08-01 was **513 suites pass, 7 fail**, and every failure predates
that branch. A re-measure on 2026-08-13 found 11 suites / 24 tests. Everything that run named is now
resolved or tracked in its own entry:

- the sandbox and ACP-stub sets (fixture binaries no test script built, cgroup delegation) — the
  fixture binaries are Bazel targets and `test_bins` stages them; the jail suites run with their
  capability config and skip loudly ([bazel.md § Non-hermetic tests](../guides/bazel.md#non-hermetic-tests)),
  and the host-capability gaps they found have their own entries
  ([unprivileged user namespaces](2026-08-02-unprivileged-userns-available-under-approximates-what-the-jail-needs.md),
  [six tests that check nothing without root](2026-12-26-six-tests-check-nothing-without-root.md));
- the LiveKit UDP port race — the tests hold the ports they use (`#bazel-only-rust` 14/16);
- the tampered-signature flake in `tddy-github` — the tampering helper works on the decoded
  signature bytes, so the refusal is `InvalidSignature` on every run;
- `cursor_agent_prerequisite_reads_include_install_dir_and_share_root` — the test is gone from
  `tddy-sandbox-recipes`.

Still open:

- `cancel_task_cancels_a_bash_pty_task` (`packages/tddy-session-lifecycle/tests/task_service_acceptance.rs`)
  — a PTY timing flake: the cancel can land before the shell has read its input.
- `sandbox_runner_streams_demo_tui_dimensions_on_session_channel`
  (`packages/tddy-sandbox-testkit/tests/sandbox_runner_behavior_acceptance.rs`) — runs under Bazel on
  Linux; it has not been confirmed on a macOS host since `#bazel-rust-2` 12/19, where it failed once
  with no failure text (the runner's in-process panic hook writes to the egress dir, so a failed
  assertion in any of the file's tests prints nothing).
