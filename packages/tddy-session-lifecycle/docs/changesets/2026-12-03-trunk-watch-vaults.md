# 2026-12-03 — The trunk watch reads the host's vaults when a read needs them

**Type:** Bug Fix

Fixed every vault-backed read through the daemon's GitHub inbox — the trunk watch's project feed,
the work queue's PR status and checks, and the session PR tab — refusing with "no credential vault
is available to this session start" on a daemon with vaults configured.

`HostTrunkSource` (`svc_trunk_watch_wiring.rs`) kept a copy of `DaemonSessionHost` taken when
`with_trunk_watch` ran, and the daemon's assembly attaches its credential vaults afterwards
(`with_credential_vaults`), so the copy held `None` forever and `project_account_token` refused
every vault-account project. The source now reads the host's vaults through a shared late-bound
cell (`HostVaults`): `with_trunk_watch` creates it and seeds it with whatever the host already
holds, `with_credential_vaults` fills it whenever the vaults are attached, and every project-account
token resolution — at a subscription's first read and on every later one — reads the cell. Either
builder order serves a vault-account project from the first read; a daemon without vaults still
refuses with the same message.

The daemon's assembly (`tddy-daemon`, `runtime/mount.rs`, `runtime/mount_host.rs`) is untouched:
the fix is order-independent, so no builder had to move. Pinned by
`tests/trunk_watch_vaults_acceptance.rs` — a host given its vaults after the trunk watch reads a
vault project's PRs with its token, a host given them before does the same (control), and a host
with no vaults still names the missing vault. The shared-repository reader selection beside this
code is a separate, still-open record
(`docs/dev/todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`).
