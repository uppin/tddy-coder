# 2026-06-28 — tddy-sandbox-cgroups

**Category:** Future enhancement
**Source:** sandbox-builder changeset, 2026-06-28

- **Minimal RO-root `pivot_root`** — the sandbox-builder changeset lands read-only bind-mounts of each declared `ReadSpec` inside the rootless jail, but the jail still shares the host filesystem root. Build a minimal tmpfs root, bind only the plan's reads + writable project/scratch/egress, then `pivot_root` into it for full filesystem write-confinement.

**What a user sees without it:** a sandboxed session's *In sandbox* shell tab on Linux (and its main jail) can
write wherever the daemon's user can. Only the paths the plan grants read-only refuse a write. Its submounts do
not: a read grant is remounted read-only at its own mount point, so a filesystem mounted *below* a granted
directory stays as writable as it is on the host.

**Work item:** "Linux sandbox: protect files outside the granted directories".

**Acceptance:** `a_jailed_shell_tab_cannot_write_outside_its_grants`
(`packages/tddy-session-lifecycle/tests/sandbox_shell_tab_jail_linux.rs`) passes with its `#[ignore]` removed. It
is ignored today because it fails: the write outside every grant succeeds.
