# 2026-12-20 — The vault prompt names where to type off this machine

The app-wide credential vault prompt offers its passphrase field only on the daemon's own machine
(`localhost`, `*.localhost`, `127.0.0.0/8`, `[::1]`). On a dashboard opened over the LAN it shows
where the passphrase is accepted instead — Tddy Desktop, or the dashboard at localhost on the
daemon's host — because the daemon refuses a passphrase that arrives from elsewhere.

Full scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
