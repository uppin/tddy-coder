# Initial discovery — `#key-unlock` prompt-inbox

Companion of [2026-12-09-key-unlock-prompt-inbox.md](./2026-12-09-key-unlock-prompt-inbox.md). Exploration 1 below is the full whole-work dump, copied; later sections are this node's own.

## Node-specific conclusions

n2: SessionNotification (tddy-daemon-kernel/src/session_notification.rs:207) is filtered by os_user server-side, so the passphrase notice carries no key path. desktop_notice_for (tddy-desktop/src-tauri/src/native_notifications.rs) sounds for PendingQuestion. Web feed: tddy-session-web/src/rpc/useSessionNotifications.ts (daemon-level). Dialog: tddy-hosts-web HostPassphraseDialog + useHostPromptAnswer; the only mounts today are CreateSessionPane.tsx:341 and SessionsDrawerScreen.tsx:492.

---

## Exploration 1 — whole-work dump (2026-12-09)

### Combined conclusions

1. **Two prompt paths already ship.**
   - **#645:** the start-time clone asks through `tddy-askpass`, which returns the **plaintext** to ssh
     (`SSH_ASKPASS_REQUIRE=force`, `AddKeysToAgent=yes`, no lifetime).
   - **#1102–#1104 (`#target-key`):** a target start or resume checks the target's git key (`ssh -G`,
     then `ssh-keygen -y -P ''` or a fingerprint in the agent). It asks the operator with
     `AskpassEndpoint::ask_operator` and loads the key with `ssh-add` on the target, passing the
     passphrase on stdin. Up to three tries. Tool-started starts fail fast.
2. **What is missing:**
   - fetch and push (`tddy-git/src/remote.rs`)
   - worktree Pull and Push (`tddy-worktree-service/src/worktree_sync.rs`)
   - the AddProjectToHost / coordinate clone (`tddy-daemon-rpc/src/project/coordinate_handlers.rs`)
   - the work-queue git tools (`queue_ports.rs:89`)
   - the agent's own git
   - the daemon→target ssh connection (`tddy-remote-shell/src/ssh.rs`, always `BatchMode=yes`)
   - mid-session target git
3. **There is no prompt surface outside the create form and the resume pane.** `useHostPromptAnswer`
   mounts only in `CreateSessionPane.tsx:341` (while submitting) and `SessionsDrawerScreen.tsx:492`
   (while resuming). The feed is per host (`StreamHostPrompts{daemon_instance_id}`), and
   `HostPromptEvent` carries no session id and no operation. The `#home-inbox`
   `StreamSessionNotifications` stream (`SESSION_NOTIFICATION_SOURCE_PENDING_QUESTION=5`) is the
   existing global surface.
4. **⚠ The prompt RPCs do not check the principal.** `stream_host_prompts_impl` and
   `answer_host_prompt_impl` (`tddy-host-service/src/service/prompts.rs:42,87`) resolve
   `session_token` to a GitHub user through `user_resolver` and never look at
   `claims.principal`. Agents hold minted tokens with `TokenPrincipal::Agent`
   (`tddy-session-split/src/agent_credentials.rs:37`) for the operator's own login. So an agent can
   read its operator's prompts, which include key paths, and can **answer** them. It cannot read
   the passphrase, because the browser encrypts it, but it can burn a prompt or supply a passphrase
   of its own.
5. **Agent tools already reach their daemon per session**, with no secret in the environment. Local
   tools use the toolcall socket (`TDDY_SOCKET`, or the session pointer `.tddy/session.json`).
   Target and split tools use `RemoteToolEnv` (daemon URL or LiveKit, with an agent-principal session
   token). `github-token` is the precedent for a per-call ask (`tddy-tools/src/github_credential.rs`).
6. **Loading into an agent without the plaintext entering the agent's process tree** follows
   #1104's target pattern: the daemon runs `ssh-add` as the key's OS user, with the passphrase on
   stdin through a throwaway askpass. On the host, that process runs as the session's OS user through
   the spawn path the clone already uses (forked worker or supervisor), so it reaches that user's own
   agent and key file. That sidesteps
   [2026-09-06-loading-a-key-needs-a-privileged-socket-path.md](../todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md),
   which concerns the in-process `WireProtocolAgentKeyAdder`. `ssh-add -t <life>` gives the
   lifetime.
7. **Same-UID limit.** An agent running as the same OS user can inspect a same-UID process (Linux
   `/proc/<pid>/environ`, ptrace) and can use whatever the agent socket holds. tddy's guarantee is
   about its own interfaces: no prompt, answer or token reaches the agent through tddy. Jailed
   sessions narrow the limit. Record it as a known limit, not a guarantee.
8. **The Coder `GIT_ASKPASS` hang** (HTTPS, not SSH) was fixed by #1083, which fails fast and names
   the URL. Out of scope here. The agent-git wrapper must not reintroduce a hang for HTTPS remotes.
9. **Stale doc.** `docs/ft/daemon/target-session-ssh-key.md` still calls nodes 2/3 "in flight", but
   #1103 and #1104 are merged.

### Operator decisions (interview, 2026-12-09)

| Question | Decision |
|---|---|
| Operations | All four: daemon-host git (fetch, push, worktree sync, add-project clone); the agent's own git; the daemon→target ssh; mid-session target git |
| Caching | The ssh-agent, **with a lifetime**; nothing on disk |
| Lifetime | A `daemon.yaml` setting, default **8 h**, for host and target agents |
| Threat model | **Load into agent.** A wrapper asks the daemon to prompt, unlock and add to the agent. No plaintext and no answerable token enter the agent's process tree |
| Who answers | Only the **GitHub user who owns the session** (today's rule) |
| Timeout / cancel | Start-time prompts keep **120 s**; mid-session prompts wait up to **10 min**; Cancel fails the operation at once |
| While waiting | **Block + notice**: one stderr line, plus an "awaiting passphrase" notice through session activity and the inbox. The agent learns only the outcome |
| Surfaces | **Inbox item** (answerable from the inbox and the session view), **Desktop OS notification**, and **peer daemons' prompts** over the common room. An app-wide dialog was not chosen |
| Tool-started starts | **Prompt the owner through the inbox** instead of failing fast |
| No-session ops | **Fail readably**. Caller-initiated RPCs (Pull/PushWorktree, AddProjectToHost) prompt their caller |
| Unify the #645 clone | **Yes, migrate** to the load-into-agent mechanism and remove the plaintext-returning askpass route |
| No agent reachable | **Fail readably**. The daemon never starts an agent |

### Exploration 1 — background Explore sweep (2026-12-09)

### 1. `tddy-askpass`

- **Files:** `packages/tddy-askpass/src/{main.rs,client.rs,prompt_text.rs}`. ssh runs the helper as
  `SSH_ASKPASS` with the question as `$1`.
- **What it relays:** only `Enter passphrase for key '<path>': ` (`prompt_text::classify`). Anything
  else is refused with exit 1.
- **How it asks:** env `TDDY_ASKPASS_URL` (`http://127.0.0.1:<port>`) and `TDDY_ASKPASS_TOKEN`, then
  `POST /rpc/askpass.AskpassService/Prompt` with a prost body. It prints the answer to stdout.
- **Daemon end:** `packages/tddy-host-service/src/askpass/`.
  - `AskpassEndpoint::start(prompts, keypair)` (endpoint.rs:36)
  - `register_clone(operator) -> CloneGrant` (:69): a 64-hex token, revoked on drop
  - `ask_reporting_rejection(token, prompt_text)` (:85)
  - `ask_operator(operator, subject) -> AskpassOutcome` (:96)
  - `Passphrase` is zeroed on drop and prints redacted.
- **Env:** `packages/tddy-spawn/src/clone_env.rs`, `CloneSshEnv::new(..).agent_socket(..).into_env()`
  (:87).
  - `GIT_SSH_COMMAND="ssh -o AddKeysToAgent=yes -o ConnectTimeout=15"`, plus `BatchMode=yes` when
    unprompted
  - `GIT_TERMINAL_PROMPT=0`, `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE=force`, `TDDY_ASKPASS_*`,
    `SSH_AUTH_SOCK`
  - Requires OpenSSH ≥ 8.4.
- **Wiring:**
  - `tddy-daemon/src/runtime/mount_host.rs:221` `bind_askpass` → `with_askpass_endpoint` (:305) →
    `LaunchSessions.askpass` (`tddy-agent-launch/src/launch_ports.rs:134`)
  - `clone_planner.rs:170` `ClonePlanner::decide(git_url)` → `register_clone` +
    `clone_ssh_env_for` (`clone_ssh_env.rs:59`)
  - With no agent, or an OpenSSH that is too old, it plans `PlannedClone::unprompted`.
  - The planner's only caller is `svc_ensure_project_available_for_start.rs:227`.
- **Docs:** `docs/ft/daemon/clone-ssh-passphrase.md`, `packages/tddy-host-service/docs/clone-askpass.md`,
  `packages/tddy-spawn/docs/clone-ssh-environment.md`.

### 2. `tddy-remote-git-repo`

- A `GIT_SSH_COMMAND` shim that carries `git-upload-pack` and `git-receive-pack` over LiveKit
  `remote_git.RemoteGitService/Serve`. It is the facilitator clone and fetch from another daemon, and
  **no SSH key is involved**.
- The planner skips it (`ClonePlan::Facilitator`).
- Used by `tddy-projects/src/project_provision.rs`, `tddy-session-agents/src/session_agent_clone.rs`,
  `hosted_clone_start.rs`, `svc_provision_agent_clone.rs` and `tddy-session-sync`.

### 3. `#target-key`

- **The key check:** `tddy-agent-launch/src/target_git_key.rs` `check_git_key_on_the_target` (:397)
  returns a `TargetKeyRefusal`. The link `~/.ssh/tddy-agent.sock` is kept by
  `tddy-remote-shell/src/pinned_agent.rs`.
- **The passphrase:** `tddy-agent-launch/src/target_key_passphrase.rs`.
  - `trait OperatorPassphrase { async fn ask(&self, operator, subject) -> AskpassOutcome }` (:33)
  - `add_key_on_the_target` (:75) writes `~/.ssh/tddy-askpass-stdin` and runs
    `SSH_AUTH_SOCK=… SSH_ASKPASS=… SSH_ASKPASS_REQUIRE=force DISPLAY=tddy ssh-add {key}`, passing the
    passphrase on stdin through `exec_streamed`.
  - `MAX_PASSPHRASE_TRIES=3`
  - `KeyPrompting::{FailFast, AskOperator{operator, asker}}` (:248)
  - `settle_the_git_key_on_the_target` (:266)
- **Fail fast:** `target_start_agent.rs:155` `start_key_prompting` fails fast when
  `orchestrator_session_id` is set, or when there is no endpoint or GitHub user.
- **Forwarding:** `StartSessionRequest.forward_ssh_agent`, `tddy-remote-shell/src/agent_forwarding.rs`,
  and the web toggle `CreateSessionForwardAgentToggle.tsx`.

### 4. Vault

- **Package:** `packages/tddy-credentials`. One Argon2id/ChaCha20 file per GitHub subject.
- **API:** `SessionVault::{put,get,list,remove}`.
- **Readers:** daemon code only. Agents get the GitHub token per call over the toolcall socket.
- **This streak:** not used. Storing a passphrase is out of scope by decision.

### 5. Remote-target ssh

- **Plain ssh:** `tddy-remote-shell/src/ssh.rs:62` `ssh_options()` sets `BatchMode=yes`,
  `ConnectTimeout=15`, `ServerAliveInterval=5`, `ServerAliveCountMax=3` and `ForwardAgent=yes|no`.
- **Coder:** `coder ssh --disable-autostart` (`coder.rs:222`), with an OpenSSH variant over
  `ProxyCommand=coder ssh --stdio` (`coder.rs:256`). Coder authenticates with its own token, not an SSH
  key from the daemon host.
- **The gap:** the daemon→plain-ssh-target key has no prompt path.

### 6. Coder `GIT_ASKPASS`

- #1082 made the hang visible, and #1083 (merged) fails at once and names the URL.
- Related todos: `2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`,
  `2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`.

### 7. The prompt plumbing

- **Proto:** `proto/host.proto`
  - `StreamHostPrompts(StreamHostPromptsRequest{session_token, daemon_instance_id})`
  - `AnswerHostPrompt(AnswerHostPromptRequest{session_token, daemon_instance_id, prompt_id, encrypted_answer})`
  - `HostPromptEvent{prompt_id, daemon_instance_id, kind, subject, host_public_key, host_public_key_fingerprint, expires_at_unix_ms, offered_auth_methods}`
  - `HostPromptKind{SSH_KEY_PASSPHRASE=1, DESKTOP_PASSWORD=2 (retired), DESKTOP_CREDENTIALS=3}`
- **Rust:** `tddy-host-service/src/host_prompts.rs`.
  - `PROMPT_TTL=120s`, `PromptKind`
  - `PendingPrompt{prompt_id, issued_for (GitHub user), kind, subject, expires_at_unix_ms}`
  - `HostPromptRegistry`
- **Web:**
  - `tddy-hosts-web/src/{useHostPrompts.ts,useHostPromptAnswer.ts,HostPassphraseDialog.tsx,hostPromptsSubscription.ts,HostKeyContinuityNotices.tsx}`
  - Slot `tddy-session-create-web/src/StartPassphrasePrompt.tsx`, filled by
    `tddy-web/src/app/HostStartPassphrasePrompt.tsx` and provided in `appClientsPorts.tsx:48`
- **Other ask-the-user channels:** `activity.proto` `AwaitQuestionAnswer` + `QuestionNotice` +
  `StreamSessionNotifications` (`#home-inbox`), `exec_tools.proto` `RequestApproval`,
  `session_agents.proto` `AnswerAgentPermission`, and `session.proto` `pending_elicitation`.
- **Ownership:** `SessionUserResolver` (`tddy-daemon-kernel/src/lib.rs:101`) and
  `config.users[] github_user → os_user` (`os_user_resolution.rs:12`).

### 8. Todos and code issues

Todos:

- `2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md` — the core gap
- `2026-10-17-clone-passphrase-prompt-verification-gaps.md`
- `2026-09-06-loading-a-key-needs-a-privileged-socket-path.md`
- `2026-09-06-ssh-agent-bounds-stop-at-the-conversation.md`
- `2026-10-24-stream-create-project-and-add-to-host-clone-progress.md`
- `2026-10-24-supervised-clone-daemon-side-test-needs-a-running-supervisor.md`
- `2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`

Code issues:

- `tddy-agent-launch`: 19 issues. `oversized-file-opencode-cli-spawn-resume.md` is **claimed** ("the
  follow-up branch after the `#live-truth` stack lands owns the split", lands after #1180).
- `tddy-host-service`: `complexity-host-messages-unlock-and-add.md`
- `tddy-daemon-rpc`: `complexity-project-coordinate-handlers-add-project-to-host-at-project-coordinate.md`
  and `oversized-file-work-queue-tools.md`
- `tddy-worktree-service`: `oversized-file-service.md`
- `tddy-askpass`, `tddy-spawn`, `tddy-remote-shell`, `tddy-git` and `tddy-hosts-web` have **no**
  `docs/code-issues/` directory (not analyzed).

Fetch and push sites without askpass:

- `tddy-git/src/remote.rs:67,124,169,226,299`
- `tddy-worktree-service/src/worktree_sync.rs:182,236`
- `tddy-daemon-rpc/src/project/coordinate_handlers.rs:46,58`
- `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work/queue_ports.rs:89`

### 9. Proto files

Under `packages/tddy-service/proto/`, the relevant ones are `askpass.proto`, `host.proto`,
`session.proto`, `worktree.proto`, `project.proto`, `remote_git.proto`, `auth.proto`, `activity.proto`,
`exec_tools.proto` and `session_agents.proto`.

### Exploration 2 — the planner's own passes (2026-12-09)

- `git log origin/master | grep -iE 'target-key|passphrase|askpass|keyring|vault'` found #645, #1102,
  #1103, #1104, #765, #711 and the #keyring 1–9 series.
- Read `docs/ft/daemon/clone-ssh-passphrase.md` (known limits: only the start clone asks) and
  `packages/tddy-host-service/docs/clone-askpass.md` (`ask_operator`, `Passphrase`, the wire).
- Read `docs/ft/web/hosts-screen-add-key.md`. The answer is RSA-OAEP under the host key, the
  fingerprint is pinned, Web Crypto requires a secure origin, and there is no "remember" by decision.
- `tddy-host-service/src/ssh_agent_add.rs`: `SshAgentKeyAdder::add_identity(os_user, &PrivateKey)`
  over the agent wire protocol, with **no lifetime constraint**.
- `tddy-tool-engine/src/shell.rs:113` and `tddy-remote-shell/src/ssh.rs:2`: `BatchMode=yes` always.
- `tddy-agent-backend/src/session_pointer.rs`: the `SessionPointer{socket, repo_dir, session_dir, remote, notify, owner}`
  pointer file, with an owner that may be the agent on an ssh target.
- `tddy-agent-backend/src/backend/mod.rs:190` `RemoteToolEnv{daemon_url, daemon_socket, session_id, session_token, …}`.
- `tddy-session-split/src/agent_credentials.rs:37` `mint_agent_session_token` →
  `TokenPrincipal::Agent`.
- `tddy-host-service/src/service/prompts.rs:42,87` resolve the user with no principal check
  (conclusion 4).
- `gh pr view 1083`: MERGED.
