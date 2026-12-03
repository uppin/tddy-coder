# Initial Discovery: A target session's git key works without the operator's computer

**Changeset**: [2026-12-03-target-key-check.md](./2026-12-03-target-key-check.md)
**Date**: 2026-12-03
**Passes**: 2

## Combined Conclusions

- **A target session** runs its agent on an SSH alias (`SshShell`) or a Coder workspace
  (`CoderShell`) that has no tddy software. The daemon keeps the PTY, and the PTY's child is the
  transport client (`transport_client`, `packages/tddy-agent-launch/src/remote_agent_launch.rs:521`).
  A tmux run puts the agent in `tmux new-session -d -s tddy-<id>` on the target, then
  `tmux attach-session` (`remote_agent_launch/target_tmux_tab.rs:127`).
- **Today the git key comes from the daemon host's agent, through forwarding:**
  - **Coder always forwards.** `CoderShell::interactive` hardcodes `--forward-agent`
    (`packages/tddy-remote-shell/src/coder.rs:504-520`, #1068). One-shot `exec` calls do not forward.
  - **SSH forwards whenever the operator's `~/.ssh/config` says so.** `SshShell` passes no
    `-A`/`ForwardAgent` option (`packages/tddy-remote-shell/src/ssh.rs:51-63`, `:126-137`).
  - **`transport_client` always copies the daemon's `SSH_AUTH_SOCK`** into the client's env
    (`remote_agent_launch.rs:540`).
  - **The agent's env takes `SSH_AUTH_SOCK` from the target login** (`TARGET_BASE_ENV`,
    `remote_agent_launch.rs:76`), so it is the forwarded socket whenever one exists.
  - So when the operator's computer sleeps or the connection drops, the socket dies and git over
    SSH fails inside a tmux session that outlives it. A re-attach does not repair a pane that
    already runs, because `update-environment` refreshes only the session env. Recorded in
    [`2026-11-28-coder-target-no-ssh-agent-forwarding.md`](../todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md)
    § *Secondary trap*.
- **The target worktree is cloned on the target, through `exec`** (`tddy_core::setup_remote_worktree`).
  This runs from `cli_session_worktree.rs::cut_worktree` → `remote_worktree_through` (`:387`), with
  the project's registered `git_url`. So the target's key must already work for the clone, not
  only for the agent.
- **Where a start settles target facts before creating anything:**
  `LaunchSessions::start_cli_harness` (`cli_branch_starts.rs:115`) calls `refuse_a_target_combination`,
  then `start_target_shell`, then `agent_to_launch` (`target_start_agent.rs:89`). The last one probes
  the agent and tmux on the target. A refusal there leaves no worktree and no session record. The
  key check belongs beside them.
- **Every target shell is built through `shell_for_session_target`**
  (`opencode_cli_spawn/session_start.rs:99`). It is called from start (`target_start_agent.rs:119`),
  resume (`opencode_cli_spawn/resume.rs:155`), extra tabs (`tab_target_shell.rs:77`, `target_shells.rs:23`),
  delete (`svc_signal_delete_session.rs:267,292`) and the hook follower (`opencode_cli_spawn.rs:122`).
  A forwarding choice threaded through it reaches all of them.
- **The persisted session record** is `SessionMetadata.target`
  (`packages/tddy-changeset/src/session_metadata.rs:129`). The struct refuses unknown fields, and
  every optional field uses `skip_serializing_if`, so a `false` flag is never written.
- **The proto:** `StartSessionRequest` ends at `with_work_queue = 51`
  (`packages/tddy-service/proto/session.proto:939`). `target = 50` is refused with several placements
  in `refuse_a_target_combination` (`start_request_checks.rs:66`).
- **The agent tool:** `StartSessionArgs` (`packages/tddy-tool-engine/src/start_session_args.rs:28-74`)
  mirrors the proto. `into_request` (`:245-292`) maps the fields; `target` is resolved by the project-home
  port (`tddy-daemon-rpc/src/exec_tool/project_home/port.rs:124-157`). The JSON schema offers `target`
  in `offer_remote_placement` (`start_session_args/schema.rs:243-254`). The
  `start_session_args_parity.rs` test fails until each proto field is offered, context-filled or
  internal. It also keeps the web fixture `start-session-tool-fields.json` current. The web parity
  spec only needs form keys ⊆ tool fields, so a new tool field does not break it.
- **What can already talk to an ssh-agent and ask for a passphrase** works only on a tddy host,
  never on a target:
  - `tddy-host-service::ssh_agent` probes over the wire protocol.
  - `ssh_agent_add` loads a key; `AddHostKey`, `StreamHostPrompts` and `AnswerHostPrompt` carry the passphrase.
  - The New-session form already mounts `StartPassphrasePrompt` during a start, used today for
    clone passphrases (`tddy-session-create-web/src/CreateSessionPane.tsx:333-340`).
  - All of this is reused by node 3, not by node 1.
- **Test seams:**
  - `InMemoryShell` (`packages/tddy-remote-shell/src/in_memory.rs`) answers scripted commands and records calls.
  - `LocalShell` runs `/bin/sh -c` on this machine.
  - OpenSSH (`ssh-agent`, `ssh-add`, `ssh-keygen`) is in the nix dev shell (`flake.nix:121`), so a real-tool
    test can run a real agent and real keys in a temp dir.
  - `ssh -G` reads `~/.ssh/config` from the passwd home, not `$HOME`, so a test cannot isolate the
    identity-file lookup. That part is exercised with `InMemoryShell` and canned `ssh -G` output.

## Exploration 1 — parent-driven grep / read

### Sequence

1. `rg -i 'forward.?agent|SSH_AUTH_SOCK|ssh-add|ssh-agent'` over `packages/` — where forwarding and
   agents are handled.
2. `gh pr view 1068` — the change that added `--forward-agent` for Coder targets.
3. Read `tddy-agent-launch/src/clone_planner.rs:1-140` — the clone's no-agent / passphrase planning.
4. Read `tddy-host-service/src/host_prompts.rs:1-120` — the prompt registry (ownership, expiry, single use).
5. Read `tddy-remote-shell/src/coder.rs:1-140,480-540` and `ssh.rs` (whole) — transport argv.
6. Read `tddy-agent-launch/src/remote_agent_launch.rs:1-140,505-570` — `TARGET_BASE_ENV`,
   `target_login_exec`, `remote_agent_command`, `transport_client`.
7. Read `tddy-agent-launch/src/target_start_agent.rs` (whole) — `agent_to_launch`, `start_target_shell`.
8. Read `tddy-host-service/src/service.rs:180-230` — `AddHostKey` / prompt RPC docs.
9. Scanned `docs/dev/todo/` for `ssh.?agent|forward|passphrase|ssh key|askpass`; read the bodies of the
   five candidates below. Listed `packages/{tddy-agent-launch,tddy-remote-shell,tddy-host-service}/docs/code-issues/`.
10. Read `remote_agent_launch/target_tmux_tab.rs:100-160` — tmux tab command.
11. Read `cli_branch_starts.rs:100-250`, `opencode_cli_spawn/session_start.rs:60-140`,
    `remote_agent_launch/target.rs:1-90`.
12. `rg 'shell_for_session_target|shell_for_target\(|SshShell::new|CoderShell::new'` — shell construction sites.
13. Read `tab_target_shell.rs:55-84`, `opencode_cli_spawn/resume.rs:140-175`,
    `tddy-changeset/src/session_metadata.rs:110-140`, `tddy-changeset/src/session_target.rs:1-60`.
14. `rg git_url tddy-agent-launch/src`; read `cli_session_worktree.rs:55-130,222-330,387-447`.
15. Read `tddy-remote-shell/src/local.rs:1-60`, `in_memory.rs:1-40` + its `pub fn` list,
    `target_start_agent_tests.rs:1-80`.
16. Read `start_request_checks.rs:60-110`, `session.proto:920-945`, both parity tests' headers.

### Notable excerpts

- `coder.rs:504` — `"--forward-agent".into(),` inside `CoderShell::interactive`.
- `ssh.rs:51` — `ssh_options()` = `BatchMode=yes, ConnectTimeout=15, ServerAliveInterval=5,
  ServerAliveCountMax=3`; asserted exactly by `the_connection_options_never_prompt_and_cannot_hang`.
- `remote_agent_launch.rs:76` —
  `const TARGET_BASE_ENV: &str = r#"HOME="$HOME" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" ${SSH_AUTH_SOCK:+SSH_AUTH_SOCK="$SSH_AUTH_SOCK"}"#;`
- `remote_agent_launch.rs:540` — `for name in ["SSH_AUTH_SOCK", "PATH"] { … local_env.push(…) }`.
- `target_tmux_tab.rs:127` — `tmux new-session -d -s <name> <inner> 2>/dev/null; <clipboard>; exec tmux -T clipboard attach-session -t =<name>`.
- `target_start_agent.rs:89-104` — `agent_to_launch` probes the agent and, for tmux, tmux, on the target.
- `cli_session_worktree.rs:238-240` — `if let Some(shell) = &start.shell { … remote_worktree_through(fs, start, git_url, &recorded, …) }`.
- `in_memory.rs:1-6` — "Scripted, not simulated. A command nothing answers exits 127".

### Deferred-work candidates read

- `docs/dev/todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md` — the forwarding gap #1068 closed
  by always forwarding; proposes opt-in and a stable socket for tmux. This change answers both.
- `docs/dev/todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md` —
  daemon-host git beyond the first clone. Same theme, but about the daemon host, not a target.
- `docs/dev/todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md` — a supervised daemon
  loading a key into another OS user's agent on the daemon host. Unrelated to a target, where the
  shell already runs as the target's login.
- `docs/dev/todo/2026-09-06-ssh-agent-bounds-stop-at-the-conversation.md` — the wire-protocol probe's
  bounds. Unrelated: a target is probed with `ssh-add -l` through the shell.
- `docs/dev/todo/2026-11-19-coder-remote-agent-local-paths.md` — other target-start defects. Unrelated.
- Code issues: `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`
  (613 > 500, unclaimed), `…/oversized-file-cli-session-worktree.md` (544 > 500, unclaimed),
  `…/complexity-remote-agent-launch-launch-on-target.md` (6 params, unclaimed),
  `packages/tddy-remote-shell/docs/code-issues/oversized-file-coder.md` (524 > 500, unclaimed).

## Exploration 2 — Explore agent: New-session UI and StartSession surface

### Findings (the agent's report, condensed to what the plan uses)

- **Proto:**
  - `StartSessionRequest` at `session.proto:704`; `SessionTarget target = 50` at `:924-931`;
    highest field `with_work_queue = 51` (`:939`); reserved `19-23`.
  - `SessionTarget` oneof `ssh`/`coder` (`:477-507`).
  - `DerivedHost` in `host.proto:472-494`, served by `ListDerivedHosts`. Agents and the UI pick a
    target by derived-host id: `<parent>/ssh/<alias>` or `<parent>/coder/<account>/<owner>/<workspace>`
    (`tddy-tool-engine/src/start_options.rs:57-70`).
- **Tool:**
  - `StartSessionArgs` (`start_session_args.rs:28-74`, `deny_unknown_fields`); `into_request` (`:245-292`).
  - `CONTEXT_FILLED_FIELDS` / `INTERNAL_START_FIELDS` (`:144-180`).
  - Schema `offer_remote_placement` (`schema.rs:243-254`).
  - The project-home port resolves `target` (`tddy-daemon-rpc/src/exec_tool/project_home/port.rs:124-157`).
  - **`spawn_conversation` never resolves `target`** (`tddy-agent-launch/src/conversation_spawn_handler.rs:82-106`):
    a target named there is silently dropped. Out of scope here; recorded as a TODO by this changeset.
- **New-session UI** (node 2's surface):
  - Host picker: `tddy-session-create-web/src/CreateSessionHostField.tsx`.
  - Placement: `useCreateSessionPlacement.ts:78-81`.
  - Form state: `useCreateSessionPaneState.tsx:323-356`. Request builder: `createSessionRequest.ts:120-165`.
  - Closest template is `CreateSessionRunInTmuxToggle.tsx`, with its acceptance spec
    `CreateSessionRunInTmuxAcceptance.cy.tsx`.
  - No story exists for `CreateSessionPane`. Stories live in `tddy-storybook/src/tddy-session-create-web/`.
- **Passphrase UI** (node 3's surface):
  - `tddy-hosts-web/src/HostPassphraseDialog.tsx`, `useHostPrompts.ts`, `useHostPromptAnswer.ts`.
  - In the New-session form, the `StartPassphrasePrompt` slot is mounted in `CreateSessionPane.tsx:333-340`
    and filled by `tddy-web/src/app/HostStartPassphrasePrompt.tsx`, with its provider in
    `tddy-web/src/app/rpc/appClientsPorts.tsx:48`.
- **Daemon entry points:**
  - `svc_start_session_core.rs:67`; `cli_branch_starts.rs:115,166`; `start_request_checks.rs:66`.
  - `target_start_agent.rs:36-110`; `opencode_cli_spawn/session_start.rs:74,99`; `harness_launch.rs:177`; `resume.rs:434`.
  - `remote_agent_launch.rs:201-235` (`RemoteLaunch`), `:349` (`launch_on_target`).
