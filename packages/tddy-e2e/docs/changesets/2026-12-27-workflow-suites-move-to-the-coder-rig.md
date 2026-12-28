# 2026-12-27 — The workflow suites move to the `tddy-coder` rig

**Type:** Refactor

`grpc_clarification`, `grpc_full_workflow` and `stdio_remote_control_acceptance` now live in `coder/tests/`
(`tddy-e2e-coder`), where they start the `tddy-coder` program instead of building a presenter and a server in the
test process. `spawn_presenter_with_grpc` and the dependencies only those suites used are gone. The wire types the
rig links are `wire/` (`tddy-e2e-wire`). See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-27-e2e-rig-of-tddy-coder.md).
