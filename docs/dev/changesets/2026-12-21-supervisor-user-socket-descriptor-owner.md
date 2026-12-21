# 2026-12-21 — A supervised per-user socket's descriptor belongs to its user

**Type:** Fix
**Packages:** `tddy-supervisor` (fix), `tddy-daemon-kernel` (tests)

The root supervisor gave each per-user daemon socket's path to its user, but not the socket itself.
On Linux the descriptor's `fstat` owner stayed root. The unprivileged daemon vets a handed descriptor
by `fstat` when it may not stat the path through the user's `0700` directory, so it refused every
user socket, and each session start failed with *"no daemon socket was handed over"* (seen on
`radxa-cm5-io`). `host_socket::prepare` now `fchown`s the listener to the user (Linux). The
daemon's strict vet is unchanged, and new root-only daemon tests pin that it still refuses a root
descriptor.

Details: [`packages/tddy-supervisor/docs/changesets/2026-12-21-per-user-socket-descriptor-owner.md`](../../../packages/tddy-supervisor/docs/changesets/2026-12-21-per-user-socket-descriptor-owner.md),
[`host-sockets.md` § Creation](../../../packages/tddy-supervisor/docs/host-sockets.md).

Found beside it and deferred: [`../todo/2026-12-21-start-options-branches-failure-fails-whole-call.md`](../todo/2026-12-21-start-options-branches-failure-fails-whole-call.md).
