# 2026-11-30 — An ssh one-shot dropped before it ends is not stopped on the target

**Category:** Bug (bounded)
**Source:** `fix/remote-call-visibility-and-cleanup` (n19) — while giving the Coder transport a
remote process-group stop for a dropped call (`RemoteGroupGuard`,
`packages/tddy-remote-shell/src/coder/remote_group.rs`).

A dropped `CoderShell::exec` now stops the command's process group on the workspace (`TERM`, then
`KILL` after the grace). An `SshShell::exec` dropped mid-command still kills only the local `ssh`
client: the remote command survives as its own process group, and an ssh drop relies on `SIGHUP`
reaching the remote shell — which a `nohup`ed or detached command, or a transport that swallows the
hangup, outlives.

**Why deferred:** the incident the change answers was on Coder, and the ssh wrapper would need its
own pgid file and stop shape (OpenSSH has no `--stdio`-independent channel to run it through — a
stop would be a second `ssh` connection per drop). The contract's `ExecObserver` plumbing and the
deadline/ledger folding already carry ssh calls, so only the cleanup is missing, not the
visibility.

**Shape of the fix:** the same wrapper pattern `bounded` uses — write the process group to a file
on the target, and have the guard run the stop through a second short-lived `ssh` invocation;
decide whether the extra connection is worth it per drop, or batch it behind the target's next
call.
