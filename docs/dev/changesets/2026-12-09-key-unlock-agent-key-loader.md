# 2026-12-09 — The key loader, and the start clone migrated onto it

**Type:** Feature

`#key-unlock` node 1 (PR #1187). One mechanism by which tddy turns a locked SSH key into a usable
one — check it, ask the session's GitHub user once, load it into the key's own ssh-agent with
`ssh-add -t <lifetime>` as that OS user with the passphrase on the load's stdin only, check again —
with the start clone as its first real caller, and the plaintext askpass route deleted.

- **`tddy-ssh-key` (new)** — the loader: `KeyLifetime` (default 8 h, from
  `ssh_keys.agent_lifetime_seconds`), `PromptWait` (120 s at a start, 600 s mid-session),
  `PromptContext`/`KeyOperation`, `PassphraseRequest`/`OperatorPassphrase`, `KeyPrompting`,
  `SshDestination` (from a git URL, port as `-p`), `KeyLoading`/`KeySite` (target, or daemon host
  with the installed stdin relay), `GitKey`, `KeyRefusal` (`status()`, `Display`), and
  `settle_key_for_ssh_host`/`settle_git_key` over any `RemoteShell`. The check (`ssh -G`,
  `ssh-keygen -y -P ''`, the agent's fingerprints) and the load (the streamed `ssh-add` with the
  passphrase on stdin, the wrong-passphrase markers, the retry to `MAX_PASSPHRASE_TRIES`) moved
  here from `tddy-agent-launch` by the restructure engine and were generalised from target to
  shell. `Passphrase`/`AskpassOutcome` moved here too; `tddy-host-service` re-exports them.
- **`tddy-spawn`** — `OsUserShell`, the daemon host as a session's OS user behind the
  `RemoteShell` port: fork + setuid on the forked-worker backend, the supervisor's relayed spawn
  (`SpawnRelayed`) on the supervised one, `SSH_AUTH_SOCK` on every command.
  `CloneSshEnv::in_batch_mode()` replaces the askpass environment; no `SSH_ASKPASS*` or
  `TDDY_ASKPASS_*` variable is ever set on a clone again.
- **`tddy-agent-launch`** — the start clone settles its key first (in the cloner closure, awaited
  through the runtime handle) and clones in batch mode; the OpenSSH 8.4 gate and the grants die
  with the route. Target starts and resumes settle through the same loader, with the configured
  lifetime; the old `target_git_key`/`target_key_passphrase` modules are gone.
- **`tddy-host-service`** — `AskpassEndpoint` binds no listener: it is the prompt asker (the
  registry's `issue_with` carries a prompt's lifetime and context), exposed as
  `impl OperatorPassphrase`. The loopback route, its HTTP handler, `CloneGrants`,
  `register_clone` and `ask_reporting_rejection` are deleted.
- **`tddy-askpass`** — repurposed as the stdin relay: prints the one line it reads, relays
  `ssh-add`'s question to stderr, opens no connection. `client.rs`, `prompt_text` and the wire
  client are gone.
- **`tddy-service`** — `askpass.proto` and `PROMPT_PATH` deleted; the generated TS re-gen'd.
- **`tddy-daemon`** — the wiring binds nothing (`askpass_prompt_asker`); the config gained
  `ssh_keys.agent_lifetime_seconds` (`tddy-daemon-kernel`).
- **`tddy-remote-shell`** — `run_to_end`/`stream`/`ChildOutput` are pub, so `OsUserShell` reuses
  the local-child machinery instead of duplicating it.
- **Templates and install** — `ssh-add`, `ssh-keygen` and `tddy-askpass` under the supervisor's
  `exec_roots`; `ssh_keys.agent_lifetime_seconds` documented in the daemon templates.

Deferred: the supervised load cannot read `ssh-add`'s stderr (the relay carries two of three
pipes), so its failure report is opaque and its retry cannot classify — recorded in
[the clone passphrase verification-gaps entry](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md);
`OsUserShell`'s two wiring seams in
[the OS-user shell seams entry](../todo/2026-12-09-os-user-shell-wiring-seams.md); four
`tddy-tools restructure` defects in `docs/dev/todo/` dated 2026-12-09.

Verification: the 23 approved acceptance tests plus unit suites green scoped locally
(`settle_key` 7, target acceptance 7, `target_git_key_acceptance` 10 rewritten onto the new
surface, clone acceptance 8, `askpass_prompt_rpc` 4, `stdin_relay` 2, `os_user_shell` 2, the
`ssh_keys` config 3, agent-launch lib 469, daemon-kernel lib 167); `cargo clippy -D warnings`
clean over the touched packages. Full breadth on CI.
