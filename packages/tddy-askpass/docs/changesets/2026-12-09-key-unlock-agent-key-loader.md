# 2026-12-09 — tddy-askpass is the stdin relay

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

The helper prints the one line it reads from its stdin — the passphrase the loader wrote — and
relays `ssh-add`'s question to stderr; it asks nobody and opens no connection. The wire client
(`client.rs`), the prompt-text classification and the URL/token environment are deleted with the
loopback route; the README describes the stdin contract.
