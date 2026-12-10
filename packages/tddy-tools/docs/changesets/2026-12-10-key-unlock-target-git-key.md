# 2026-12-10 — `git-ssh` asks the session's daemon over its own-session path on a target

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7)

`run_git_ssh` gains its remote branch: with no `TDDY_SOCKET` — the agent runs on a target — the
wrapper builds the session from its environment the way `tddy-tools notify` does
(`NotifySession::from_lookup`) and asks the session's daemon with `SettleOwnSshKey`
(`request_ssh_key_over_the_daemon`), presenting the session's credentials, with **no deadline**:
the settle waits as long as the owner needs. The local toolcall-socket branch and the remote branch
share one waiting line (half a second in, once) and one answer handling: `READY` execs
`ssh -o BatchMode=yes`, a refusal or an unanswered or cancelled prompt exits non-zero with its
reason and ssh does not run. `Transport` gains `call_unbounded` beside `call` — the notify calls
keep their 10 s budget; neither the transport here nor the `tddy-rpc` one under it imposes a
deadline of its own. The CLI-level behaviour is pinned in `tddy-tools-cli`
(`git_ssh_over_daemon_cli`). Shipped state:
[A target session's git key](../../../docs/ft/daemon/target-session-ssh-key.md).
