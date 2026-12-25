# 2026-12-25 — fix(actions): pipeline stage feed no longer fails the pipeline with Broken pipe

**Type:** Bug fix (runtime race)
**Branch:** `fix/bazel-pipeline-runtime-broken-pipe` (base `master`)

`tddy-actions`' `test-pipeline_runtime_unit` test
`pipeline_action_runs_mapper_primary_transform_and_validates_output` failed in #1362's
Linux CI with `status=Failed { message: "io error: Broken pipe (os error 32)" }`, and
reproduces on this board under CPU load (23 of 30 runs).

## Cause

`PipelineRuntime`'s stage runner (`packages/tddy-actions/src/pipeline.rs`, `run_stage`)
fed a stage's stdin with a sequential `write_all` *before* waiting on the child. A stage
that prints its result and exits without reading stdin — the common output-transform
shape, e.g. `printf '<json>'` — closes the read end of the pipe as soon as it exits.
Under load the parent task is descheduled between spawn and the write, the child exits
first, and the write fails with EPIPE, failing the whole pipeline. Below a pipe buffer
of input the failure is racy; above it (input larger than 64 KiB with an early-exiting
reader) it is deterministic.

## Decisions

The fix is in the production runner, not the test: the race exists for every pipeline
whose transform does not consume its stdin, so a test-side change would leave real
pipelines failing under load. This is not a test-only fallback — no behaviour depends
on the test environment. The stage's exit status remains the verdict on the stage;
a Broken pipe on the feed only means the stage stopped consuming input, which is its
own choice (the shell equivalent is `producer | head`). Any other feed error still
fails the pipeline.

## Change

- `packages/tddy-actions/src/pipeline.rs`: `run_stage` now feeds stdin concurrently
  with `wait_with_output` (`tokio::join!`). The feed owns the stdin pipe, so it closes
  when the feed ends and a stage that reads to EOF can finish; a `BrokenPipe` from the
  feed is ignored, other I/O errors still propagate. Feeding concurrently also removes
  the latent deadlock where a stage fills its stdout while the parent is still blocked
  writing a large stdin.
- `packages/tddy-actions/tests/pipeline_runtime_unit.rs`: new regression test
  `pipeline_action_survives_a_transform_that_never_reads_stdin` — the primary emits
  ~240 KB and the transform never reads stdin. It fails deterministically on the old
  runner with the CI message and passes on the new one.

## Checked (Linux arm64, Bazel only)

- Red before: `--runs_per_test=30` under 32 CPU burners, 23/30 failed with
  `io error: Broken pipe (os error 32)`; the new test alone also fails on the old
  runner without load.
- Green after: same load, 30/30 pass; `scripts/bazel-acceptance.sh
  bazel/acceptance/runtime-libs.txt` passes all 36 tests.
- Cargo not run locally; CI verifies the cargo side.
