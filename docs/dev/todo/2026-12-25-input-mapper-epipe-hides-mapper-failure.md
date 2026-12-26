# 2026-12-25 — An input mapper that exits without reading its input is reported as a broken pipe

**Category:** Flaky test with a production cause — found at PR #1374 `/pr-wrap` (`#flat-deps` 4/15)

`run_input_mapper_for_envelope` (`packages/tddy-session-actions/src/session_action_pipeline/spawn.rs`) spawns the
mapper and then writes the action input to its stdin. A mapper that exits without reading it can be gone before the
write, which then fails with `EPIPE`, and the function returns `SessionActionPipelineError::Io` instead of
`InputMapperFailed` with the mapper's exit code and stderr.

`packages/tddy-tools/tests/session_action_pipeline_integration.rs`,
`session_action_input_mapper_failure_surfaces_structured_error` (mapper: `sh -c 'exit 1'`), shows it:

```bash
bazel test //packages/tddy-tools:test-session_action_pipeline_integration --runs_per_test=20
```

On a 16-core Linux host it failed 7 of 20 runs on `master` (`9d4918d81`) and 8 of 20 on PR #1374's branch, with
`Io(Custom { kind: Other, error: Error("Broken pipe (os error 32)", ..) })`.

**Why deferred:** the cause is in `tddy-session-actions`, which PR #1374 does not touch, and the fix changes which
error a caller sees, while that PR changes no behaviour.

**What closing it would take:** treat a `BrokenPipe` from the stdin write as the mapper having stopped reading, go on
to `wait_with_output`, and let the exit status decide; keep every other write error. Red first with a mapper that
exits before the write.
