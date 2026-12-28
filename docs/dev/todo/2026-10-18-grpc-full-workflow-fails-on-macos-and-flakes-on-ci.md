# 2026-10-18 — `grpc_full_workflow::full_workflow_asserts_each_state_transition` fails on macOS and flakes on CI

**Category:** Known failing test (macOS, two of two runs), flaky (CI)
**Source:** scoped verification of [#645](https://github.com/uppin/tddy-coder/pull/645) and the CI attempts of
[#651](https://github.com/uppin/tddy-coder/pull/651)
**Narrowed 2026-12-27** by the change that moves the suite (`#e2e-rigs 1/6`): the cause below is still unknown.

The suite now lives at `packages/tddy-e2e/coder/tests/grpc_full_workflow.rs`. It starts `tddy-coder` through
`tddy-e2e-coder` and drives the whole workflow (interview, plan, acceptance tests, red, green, demo, evaluate, validate,
refactor) through a gRPC stream. The failure it reported was:

```text
Expected WorkflowComplete event (got 185 state transitions)
```

- **Done by the move:** the suite waits for the `WorkflowComplete` event itself, bounded per event, instead of a timed drain
  loop of 300 × 100 ms. The loop measured how fast a presenter thread and a gRPC stream delivered the last event, not
  whether the workflow completed.
- **Open, macOS:** no run of the moved suite has been made. Both failures above were on the old in-process suite, which is
  gone. This host cannot give a macOS run.
- **Open, CI:** the flake (`FLAKY 2/3` in one of four attempts on #651) has not been looked at on the new path.
- **Open, cause:** if the moved suite still fails on macOS, the completion event is either late or lost. A run with
  `RUST_LOG` raised and `--nocapture`, compared with a Linux run, tells which. A lost event is a product defect in the stream.

**Why deferred:** nobody has looked at it with logging, and it does not gate any PR (macOS-only, and retried to green
on CI).
