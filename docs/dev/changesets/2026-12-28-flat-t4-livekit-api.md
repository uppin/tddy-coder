# 2026-12-28 — LiveKit values, the session catalog's api, and the chat-side Telegram state

**Type:** Refactor

`#flat-t4` 7 (PR #1546) cuts eight deep to deep edges from the flat-dependency allowlist without a
behaviour change: `P53` (`tddy-bsp` → `tddy-session-catalog`), `P360` (`tddy-telegram-control` →
`tddy-telegram`), `T5` (`tddy-daemon-auth` → `tddy-daemon-livekit`), `T26` (`tddy-screen-sharing` →
`tddy-livekit`), `T29` (`tddy-session-files` → `tddy-livekit`), and `T52`, `T53`, `T54`
(`tddy-worktree-service` → `tddy-daemon-auth`, `tddy-daemon-livekit`, `tddy-livekit`).

- `tddy-livekit/api` holds three values: the chunk-frame limit, the broadcast payload limit and the
  default JWT TTL. A unit test pins the TTL to the LiveKit SDK's own default. Token minting and the
  transport are behaviour and stay in `tddy-livekit`.
- `tddy-session-catalog/api` holds the catalog values and the ports `BuildCatalogProvider`,
  `SessionCatalogs` and `BuildTargetListing`. `tddy-bsp` names only the api; the wiring registers its
  provider and hands it `SqliteSessionCatalogs`.
- The elicitation lease, the tracked-session gate, the elicitation chat lines and the GitHub-login
  binding live in `tddy-telegram-control`, their only deep consumer. `tddy-telegram` is the transport
  and the integration status. The recording sender is test support of `tddy-telegram-control`, and
  `run_telegram_bot` is generic over `TelegramSender`.
- Suites that need the real room-token minter or a LiveKit room live in the tests-only parts
  `tddy-daemon-auth/whole/wiring-tests` and `tddy-worktree-service/whole/wiring-tests`.
- Code-issue measurements (production lines): `telegram_bot.rs` 798 → 809, `telegram_notifier.rs`
  1243 → 1232, `tddy-coder` `run.rs` 2338 → 2341; all stay open.

Durable reference:
[`tddy-session-catalog` architecture](../../../packages/tddy-session-catalog/docs/architecture.md),
[`tddy-telegram-control` architecture](../../../packages/tddy-telegram-control/docs/architecture.md),
[flat dependencies](../guides/flat-dependencies.md).
