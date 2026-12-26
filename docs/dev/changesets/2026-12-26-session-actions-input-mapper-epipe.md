# 2026-12-26 — An input mapper that exits before reading its input reports its own result

**Problem.** `run_input_mapper_for_envelope` (`tddy-session-actions`) writes the action input to the mapper's stdin after
spawning it. A mapper that exited without reading (`sh -c 'exit 1'`) could be gone before the write, which failed with
`EPIPE`, so the caller got `SessionActionPipelineError::Io` instead of `InputMapperFailed` with the exit code and
stderr. On `master` this made `session_action_input_mapper_failure_surfaces_structured_error` fail in 7 of 20 runs.

**Fix.** A `BrokenPipe` from that write now means the mapper stopped reading: the function waits for it and lets the exit
status decide — non-zero is `InputMapperFailed`, zero parses its stdout as before. Every other write error stays `Io`.

**Evidence.** `tests/session_action_input_mapper_unread_input.rs` uses an input larger than the pipe buffer, so the
broken pipe happens on every run; both its tests failed with `Io(Broken pipe)` before the fix. After it, that target and
`//packages/tddy-tools:test-session_action_pipeline_integration` each passed 40 of 40 runs.

**Second flake in the same target.** `session_action_input_mapper_emits_valid_args_env_json` failed in 1 of 40 runs with
`ETXTBSY`: it exec'd a script it had just written while sibling test threads were forking. It now runs the script as
`/bin/sh <script>`.
