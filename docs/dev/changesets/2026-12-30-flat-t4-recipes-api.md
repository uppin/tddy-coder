# 2026-12-30 — Workflow recipes behind an api

**Type:** Refactor

PR #1605 (`#flat-t4` 37) puts `tddy-demo-vm-service`, `tddy-session-files`,
`tddy-session-lifecycle`, `tddy-tools` and the tests of `tddy-daemon-rpc` on the new
`tddy-workflow-recipes/api`, without a behaviour change. The rows `P170`, `P277`, `P315`, `P384` and
`T13` leave the allowlist.

- The api holds the supported recipe names, the session artifact manifest with a port that finds one
  by recipe name, a goal-schema port, and the demo plan with a port that reads it. `tddy-daemon` and
  `tddy-tools-cli` pass the recipes' implementations in.
- A session host is given its manifest source with `with_artifact_manifests`, and its demo-plan
  reader with `with_demo_vm(vm, demo_plans)`. Without them, listing sessions and starting a demo VM
  fail with `FAILED_PRECONDITION`.
- The two managed-workflow suites of `tddy-session-lifecycle` are wiring tests of
  `tddy-workflow-recipes`, and the persist-changeset schema suite of `tddy-tools` is one of that
  crate's own tests.
- `P36` (`tddy-agent-launch`) stays: its port would have to return `Arc<dyn WorkflowRecipe>`, and
  that trait has no api yet.

Durable reference:
[`demo-vm-service`](../../../packages/tddy-demo-vm-service/docs/demo-vm-service.md),
[host documents and attachments](../../../packages/tddy-session-files/docs/host-documents-and-attachments.md).
