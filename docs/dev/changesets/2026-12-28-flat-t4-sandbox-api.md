# 2026-12-28 — Daemon-sandbox api, and the backend choice moved to wiring

**Type:** Refactor

PR #1550 (`#flat-t4` 11) cuts the allowlist rows `P61` (`tddy-cli-sessions` →
`tddy-daemon-sandbox`), `P115` (`tddy-daemon-livekit` → `tddy-daemon-sandbox`), `P249`
(`tddy-session-activity` → `tddy-daemon-sandbox`), `P157` (`tddy-daemon-sandbox` →
`tddy-sandbox-cgroups`), `P158` (`tddy-daemon-sandbox` → `tddy-sandbox-darwin`), `P159`
(`tddy-daemon-sandbox` → `tddy-sandbox-qemu`), `T23` (`tddy-sandbox-darwin` →
`tddy-sandbox-recipes`) and `T34` (`tddy-session-lifecycle` → `tddy-sandbox-cgroups`).
`P160` (`tddy-daemon-sandbox` → `tddy-sandbox-recipes`) is restored, for follow-up node SR2.

- A new `tddy-daemon-sandbox/api` holds `SessionScopedResource`, `RUNNER_PID_FILE`,
  `workspace_sandbox_platform_support()` and the `SandboxBackend` port; the three light
  callers above import from the api, and daemon-sandbox re-exports each value at its old path.
- daemon-sandbox spawns only through `SandboxBackend`, read from an install slot shaped like
  its stdio framing. A missing backend is `SandboxError::Unsupported` naming the slot — no
  fallback to an unconfined spawn. The platform choice (QEMU when
  `TDDY_SANDBOX_BACKEND=qemu`, else Seatbelt / cgroups) moves verbatim into the wiring part
  `tddy-daemon-sandbox/whole` as `PlatformSandboxBackend`; `tddy-daemon`, `tddy-sandbox-app`
  and `tddy-tools-cli` install it at startup.
- The macOS probe `detect_allow_read_paths` moves from `tddy-sandbox-darwin` into
  daemon-sandbox's `runner_paths.rs`, so plan building needs no backend.
- Suites that spawn a real jail move to tests-only parts that install the backend:
  daemon-sandbox's to `whole/wiring-tests`, session-lifecycle's to a new `whole/jail-tests`,
  daemon-rpc's to `whole/wiring-tests`, and darwin's `profile_loopback_validity` to its
  `whole/wiring-tests`.
- One behaviour change, on other OSes only: `spawn_confined_plan`'s message "sandbox action
  execution requires macOS or Linux" gives way to `spawn_sandbox_plan`'s "platform sandboxes
  are not available on this OS".

Durable reference:
[`tddy-daemon-sandbox architecture`](../../packages/tddy-daemon-sandbox/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).

## Decisions

- **Wrap (this entry):** the WIP changeset `docs/dev/1-WIP/2026-12-28-flat-t4-sandbox-api.md`
  is deleted at wrap; its lasting content (the api/whole split, the install slot, where the
  real-jail suites live, and the deferred `P160`/SR2) now lives in
  [`packages/tddy-daemon-sandbox/docs/architecture.md`](../../packages/tddy-daemon-sandbox/docs/architecture.md),
  and this file is the history entry. Docs only — no code changes in the wrap commit.
- **P160 restored:** cutting daemon-sandbox→recipes needs a recipes `:api` plus a
  `SandboxRecipes` port installed beside `SandboxBackend`, after C1 #1539; it is follow-up
  node SR2. Folding recipes into daemon-sandbox was rejected (deletes a crate, grows a deep
  module).
- **Install slot, not a parameter:** `SandboxPorts` (#1483) is a contract and cannot name
  `SandboxPlan`; threading a second handle would change every caller in five crates.
- **The port lives in daemon-sandbox's api**, not `tddy-sandbox/api`: daemon-sandbox owns the
  need, and the backend crates stay untouched.
