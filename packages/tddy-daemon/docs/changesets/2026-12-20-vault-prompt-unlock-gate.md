# 2026-12-20 — The served build carries the vaults and the shared throttle

**Type:** Feature

The runtime mount wires the daemon's open vaults and the one `UnlockThrottle` onto the served
build (`mount_host.rs` 543 → 548 production lines; `identity.rs` carries the throttle). The
start's vault gate reads them; a host that keeps no vaults settles nothing and reads fail
per-read, as before.

`mount_host.rs` is not split here — the split stays deferred by the operator's 2026-12-19
decision. Recorded in [`oversized-file-mount-host.md`](../code-issues/oversized-file-mount-host.md).

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
