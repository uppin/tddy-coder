# 2026-12-20 — Hand every RPC its loopback peer; serve on a caller-bound listener

**Type:** Feature

The web server builds its service with `ConnectInfo`, so every RPC the router serves knows its
connection's peer. New `serve_web_bundle_on` serves on a listener the caller already bound (the
existing entry point binds, then delegates), so tests need no readiness wait.

Cross-package scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
