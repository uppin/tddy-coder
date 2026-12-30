# 2026-12-30 — Spawning a session's process behind tddy-spawn's interface

**Type:** Refactor

PR #1612 (`#flat-t4` 63) cuts the allowlist row `P359` (`tddy-telegram-control` -> `tddy-spawn`).

- `packages/tddy-spawn/api` holds the port `SessionSpawner` and its values: `SessionSpawnRequest`,
  `SpawnOptions`, `SpawnResult`, `SessionSpawnError`.
- `BackendSessionSpawner` (`tddy-spawn`) implements it over `tddy-supervisor`, the forked worker or
  this process. `tddy-daemon` injects it into `TelegramWorkflowSpawn`.
- `LiveKitCreds`, `livekit_creds_from_config` and `livekit_spawn_daemon_instance_id` are
  `tddy-daemon-kernel-config`'s (`livekit_creds`). `tddy-agent-launch` and `tddy-session-lifecycle`
  change import paths only; dashboard starts and resumes still pick the backend themselves.

## Decisions

- The port takes one request and has one method. The backend choice is not in the api: a caller that
  saw it would match on it, and a third way to spawn would then change every caller.
- The spawner owns the spawn's deadline and its error is typed: the message says who did not answer,
  which a caller that does not know the backend cannot.
- **One timing changes.** A Telegram start resolves its inputs on the blocking pool under a deadline
  of its own (`spawn_worker_request_timeout`, text `spawn timed out after ..`), and the spawn's
  deadline starts after that. Before, an unsupervised start resolved them inside the spawn's deadline,
  and a supervised one resolved them on the runtime's thread with no deadline. Rejected: a request
  built by a closure the spawner runs, which keeps the timing but puts the caller's work inside the
  port.
- `SpawnOptions` moved whole, with the fields Telegram leaves empty: every field has a caller.
- `LiveKitCreds` is the config library's, not the api's: a library may not take a type from an api.
- No default spawner: the field is required.
- The end of a spawned tool and the signals to it are not in the port; the node that moves dashboard
  starts behind it adds them.

Durable reference: [`spawning-as-another-user.md`](../../../packages/tddy-spawn/docs/spawning-as-another-user.md),
[`architecture.md`](../../../packages/tddy-telegram-control/docs/architecture.md).
