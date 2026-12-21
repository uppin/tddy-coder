# 2026-12-21 — A supervised daemon serves a handed per-user socket without stat-ing its path

**Type:** Fix
**Packages:** `tddy-daemon-kernel`

Follow-up to #1286. With the handed socket now adopted, every session start of a mapped user on a
supervised Linux host failed with *"stat the bound socket: Permission denied"*. Every later one was
refused as *"gone or no longer accepting"*. The daemon stat-ed the socket's path to record and
re-check its file identity, and its account may not search the user's `0700` directory. A server now
records whose file it serves. A socket the daemon bound keeps the exact `(dev, ino)` check. A socket
the supervisor handed over is never stat-ed, and is served for as long as its listener accepts.

Details: [`packages/tddy-daemon-kernel/docs/changesets/2026-12-21-handed-socket-served-without-path-stat.md`](../../../packages/tddy-daemon-kernel/docs/changesets/2026-12-21-handed-socket-served-without-path-stat.md),
[`daemon-kernel.md`](../../../packages/tddy-daemon-kernel/docs/daemon-kernel.md),
[`host-sockets.md` § Adoption in the daemon](../../../packages/tddy-supervisor/docs/host-sockets.md).
