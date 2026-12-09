# 2026-12-09 — The key loader: check, ask, load with a lifetime, check again

**Type:** Feature

`#key-unlock` node 1 (PR #1187) created this crate. See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

The surface: `KeyLifetime` (default 8 h, from `ssh_keys.agent_lifetime_seconds`), `PromptWait`
(120 s at a start, 600 s mid-session), `PromptContext`/`KeyOperation`,
`PassphraseRequest`/`OperatorPassphrase`, `KeyPrompting`, `SshDestination` (from a git URL,
an explicit port as `-p`), `KeyLoading`/`KeySite`, `GitKey`, `KeyRefusal` (`status()`,
`Display`), `settle_key_for_ssh_host`/`settle_git_key` over any `RemoteShell`, and
`MAX_PASSPHRASE_TRIES`. `Passphrase`/`AskpassOutcome` live here; `tddy-host-service`
re-exports them.

The check (`ssh -G`, `ssh-keygen -y -P ''`, the agent's fingerprints) and the load (streamed
`ssh-add -t`, the passphrase on stdin, the wrong-passphrase markers, the retry) moved here from
`tddy-agent-launch` by the restructure engine and were generalised from target to shell. On a
target the loader writes the stdin askpass helper into the login's `~/.ssh` and pins
`TDDY_AGENT_LINK`; on the daemon host it uses the installed `tddy-askpass` and writes nothing.
