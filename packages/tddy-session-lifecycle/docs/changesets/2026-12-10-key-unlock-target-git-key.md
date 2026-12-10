# 2026-12-10 — The served activity service settles target sessions' SSH keys

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7)

`PeerRoutedActivity::settle_own_ssh_key` is not routed, for the same reason `RenameOwnSession` is
not: `tddy-tools git-ssh` runs inside the session it settles a key for, and asks the host that
holds it. The served `ActivityServiceImpl` is built with the daemon-wide settle wired in
(`svc_activity_ports.rs`): `LaunchSessions::own_session_ssh_keys()`, which resolves a session's
recorded owner and target shell and settles the key on the target. Shipped state:
[A target session's git key](../../../docs/ft/daemon/target-session-ssh-key.md).
