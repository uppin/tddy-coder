# 2026-12-19 — A session started before `#orch-git-ssh` has no hook token, so its `git-ssh` cannot settle

**Category:** Known limit (found in `/green` of PR #1243, `#orch-git-ssh` 1/2)
**Source:** `packages/tddy-agent-launch/src/cli_agent_steps/resumed_wiring.rs` (`resumed_session_wiring`), `packages/tddy-agent-launch/src/notify_env.rs` (`own_session_env`), `docs/ft/daemon/clone-ssh-passphrase.md` § Known limits

Every CLI start now mints a `hook_token`, which is what `tddy-tools git-ssh` authenticates its
`SettleOwnSshKey` with. A session started **before** that change by an agent without
`Capability::OperatorNotify` recorded none. A resume reuses only the recorded token — minting one would
mean persisting new session metadata on resume, and sandboxed sessions deliberately carry no token — so
such a session resumes with no own-session credentials and `git-ssh` refuses until the session is
restarted (a new start mints one).

**What would close it:** decide whether a host-run (non-sandboxed) resume may mint and persist a
`hook_token` when the record has none (a metadata write on resume, refused for sandboxed sessions), and
if so do it in `resumed_session_wiring`; otherwise leave the restart as the documented remedy.
