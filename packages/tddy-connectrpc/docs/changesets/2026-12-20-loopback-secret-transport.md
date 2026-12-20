# 2026-12-20 — Stamp every HTTP call with its connection peer

**Type:** Feature

`handle_rpc` reads `ConnectInfo<SocketAddr>` and the `Forwarded` / `X-Forwarded-For` headers and
stamps `RequestMetadata::over_http_from`. A missing peer fails closed; a header only subtracts
locality.

Measurement: `handle_rpc` 141 → 142 production lines (one hoisted binding; nesting, branches and
exits unchanged) — see `../code-issues/complexity-router-handle-rpc.md`, which stays open.

Cross-package scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
