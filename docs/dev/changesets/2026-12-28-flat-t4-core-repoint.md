# 2026-12-28 — Nine callers off the `tddy-core` facade

**Type:** Refactor

PR #1539 (`#flat-t4` 1) points nine crates at the owners of what `tddy-core` only re-exported,
cutting the allowlist rows `P38` (`tddy-app-debug` → `tddy-core`), `P106`
(`tddy-daemon-kernel`), `P165` (`tddy-demo-vm-service`), `P181` (`tddy-host-roster`), `P228`
(`tddy-sandbox-recipes`), `P234` (`tddy-screen-sharing`), `P272` (`tddy-session-files`), `P337`
(`tddy-session-tool-client`) and `P391` (`tddy-work-queue`) without a behaviour change.

- Callers name the `tddy-changeset` and `tddy-session-store` apis, the
  `tddy-ssh-key/login-run` library and the `tddy-workflow` contract.
- `tddy-agent-backend` gains the library part `spawn-env` (`env_non_empty`), re-exported as
  `tddy_agent_backend::spawn_env`.
- `HarnessRoute`, `RouteFile` and `RouteSecret` live in `tddy_agent_backend::api::provider_route`,
  re-exported by `provider_route`.
- `tddy_changeset::api::session_metadata` re-exports `is_orchestrator_role` and `paired_agent`.
- Code-issue measurements: `tddy-session-files` `service.rs` 604 → 606 production lines (import
  wrapping, stays open); `screen_sharing_service_tests.rs`, `repoint_work_item` and
  `pull_base_into_node_branch` unchanged.

Durable reference: [`packages/tddy-agent-backend/docs/architecture.md`](../../packages/tddy-agent-backend/docs/architecture.md).
