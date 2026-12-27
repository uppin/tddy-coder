# 2026-12-27 — The `tddy-coder` workflow suites start the program instead of linking it

**Type:** Refactor, with one product fix

`#e2e-rigs 1/6` ([#1450](https://github.com/uppin/tddy-coder/pull/1450)).

- **Two packages.** `tddy-e2e-wire` (`packages/tddy-e2e/wire`) holds the client types of `tddy.v1.TddyRemote` and
  the RPC envelope, generated from the `.proto` files. `tddy-e2e-coder` (`packages/tddy-e2e/coder`) is the rig: it
  starts the `tddy-coder` program as a runfile and drives it over gRPC and over stdio. It links no other crate of
  this repository, and has its own client of the framed stdio protocol.
- **Suites moved** from `tddy-e2e` to the rig: `grpc_clarification`, `grpc_full_workflow`,
  `stdio_remote_control_acceptance`. `spawn_presenter_with_grpc` and the dependencies only they used are gone.
  The rig's suites are tagged `e2e`, as they were in `tddy-e2e`: CI builds and lints them and does not run them.
- **Dependency guard.** Two classes, `wire_protocol` and `e2e_rig`: a rig's edges lead to wire-protocol targets and
  other rigs only ([flat-dependencies](../guides/flat-dependencies.md#the-classes)). The reading of Bazel's and
  Cargo's graph moved unchanged from `tools/flat-dependencies/guard.py` to `graph.py`, which left `guard.py` under
  the 500-line budget (529 before this change, 398 after).
- **Product fix (operator decision, 2026-12-27).** With `--grpc` in the full workflow, a client that connected after
  a question was asked was never told it: `TddyRemote` was served from the raw presenter handle, live events only.
  It is now served from the view factory, as over stdio and LiveKit. Found by the rig's `grpc_clarification`, which
  failed 2 of 20 runs; `a_client_that_connects_after_a_question_was_asked_is_told_the_question` pins it.
- **Measured.** A suite links one library of ours, where it linked 90. Rebuilding the three suites after a public change
  in `tddy-core` took 60 to 65 s before (37 actions) and 67 to 91 s after (27 actions, on a busier host): the suites no
  longer recompile, but the program they start does and sets the time. One build of it serves any number of suites.
- **Backlog.** [`grpc_full_workflow` fails on macOS and flakes on CI](../todo/2026-10-18-grpc-full-workflow-fails-on-macos-and-flakes-on-ci.md)
  is narrowed, not closed: the suite now waits for the completion event, and no macOS run has been made.
