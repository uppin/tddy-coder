# Initial Discovery: A form start asks for a target key's passphrase and loads it into the target's agent

**Changeset**: [2026-12-03-target-key-passphrase.md](./2026-12-03-target-key-passphrase.md)
**Date**: 2026-12-03
**Passes**: 2

## Combined Conclusions

- **The prompt machinery exists. It is reused as is, plus one public entry.**
  - `AskpassEndpoint` (`packages/tddy-host-service/src/askpass/endpoint.rs`) already issues an
    `SshKeyPassphrase` prompt for a GitHub user, waits up to `PROMPT_TTL` (120 s) for the encrypted
    answer and decrypts it into a zero-on-drop `Passphrase`. Its only entry is token + ssh-prompt
    text (`ask`), built for the clone helper.
  - Node 3 adds `AskpassEndpoint::ask_operator(operator, subject)`, a public wrapper over the private
    `Core::prompt_for_answer`.
- **`LaunchSessions` already holds the endpoint.** `launch_ports.rs:135-137`
  `askpass: Option<Arc<AskpassEndpoint>>`, wired from `tddy-daemon/src/runtime/mount_host.rs:172-188`.
  It also holds `user_resolver`, which maps a session token to its GitHub user. No new daemon wiring
  is needed.
- **The form's passphrase slot already listens on the right host.** A derived-host start's starting
  host is the parent daemon, and that is where the prompt is issued (`useStartingHost.ts`,
  `useDerivedHostSelection.ts:24`). The dialog shows the prompt's `subject`, which carries
  `<key> on <target>`. No change to the start form.
- **A resume has no passphrase slot.** `tddy-session-web` resumes through the unary
  `ResumeSession` (`useSessionAttachment.ts:147`, `useSessionsDrawerPaneActions.ts:105`). The slot
  provider is app-wide (`tddy-web/src/app/rpc/appClientsPorts.tsx:48`), and `tddy-session-web`
  depends on `tddy-session-create-web`, so the sessions pane can mount `StartPassphrasePrompt` while
  a resume is in flight. `sessionSeams.test.ts:41-47` requires the slot to be used, never
  `HostStartPassphrasePrompt` directly.
- **Form start vs tool start.**
  - The `StartSession` exec tool and `spawn_conversation` always fill `orchestrator_session_id`; the
    form never does (`port.rs:140-146`, `conversation_spawn_handler.rs:93-100`). The operator chose
    this as the signal: non-empty means fail fast.
  - Resume has no such field. Its only in-process callers resume project-home sessions
    (`svc_ensure_project_home.rs:310`, `exec_tool/project_home/turn.rs:69`), which never run on a
    target. So every resume may ask, and the wait is bounded by `PROMPT_TTL`.
- **Stdin over Coder is written to a temp file** (`coder/one_shot.rs:50-87`). That breaks the PRD's
  "never in a file", so `ssh-add` runs through `exec_streamed`, which is real pipes for SSH and for
  Coder (OpenSSH over `coder ssh --stdio`).
- **ssh-add's askpass is a program.** A helper with no secret in it (`IFS= read -r l; printf '%s\n' "$l"`)
  is written with `write_file` to `~/.ssh/tddy-askpass-stdin` (owner-only). `ssh-add` runs with
  `SSH_ASKPASS=<helper> SSH_ASKPASS_REQUIRE=force DISPLAY=tddy`, plus `SSH_AUTH_SOCK=<agent>` from
  node 1's typed `NotLoaded` refusal.
  - `DISPLAY` with no tty makes an OpenSSH older than 8.4 use the askpass too, so no version probe
    is needed.
  - A wrong passphrase makes ssh-add ask again. The helper then reads EOF and ssh-add exits
    non-zero with `Bad passphrase`.
- **Node 1's surface was fixed for this node** (4b755c7a6 on #1102):
  `check_git_key_on_the_target -> Result<TargetGitKey, TargetKeyCheckFailure>`, with the typed
  `Refused(TargetKeyRefusal::NotLoaded { key, agent, .. })`. The link is pointed at the agent on that
  refusal too.
- **The dialog has no "previous answer rejected" field** (`HostPromptEvent`, `host.proto:316-335`),
  so the second prompt's subject says so.

## Exploration 1 — whole work (copied from node 1's discovery)

See node 1's `2026-12-03-target-key-check-initial-discovery.md` on #1102
(`fix/remote-session-ssh-key-resolution`). It holds the parent-driven greps and reads of the
transports, the target start path, `shell_for_session_target` and the deferred-work scan. This node
inherits them through its base branch.

## Exploration 2 — Explore agent: the passphrase prompt path and ssh-add on a target

## Discovery dump: `#target-key` 3/3, the passphrase prompt and `ssh-add` on the target

Repo root (all paths below are under it): `/Users/mantasi/Code/tddy-coder/.worktrees/fix-remote-session-ssh-key-resolution`
Branch HEAD: `412d3ffa6 docs(agent-launch): acceptance tests approved (#target-key 1/3)` (node 1 is in red: its bodies are `todo!()`).

---

### 1. Sequence of searches and reads, and why

1. `git log -5`, then `ls` of `packages/tddy-agent-launch/src`, `packages/tddy-host-service/src`, `.../src/askpass`, both `docs/code-issues` dirs, and `docs/dev/todo | grep pass|prompt|ssh|askpass|key`. Purpose: orient, and find the candidate files and records.
2. Read `packages/tddy-agent-launch/src/target_git_key.rs`, the node 1 surface the caller named.
3. `wc -l` on the askpass, prompt, keypair, host_messages, clone_* and launch_ports files. `find` for anything named `*askpass*`. Read `docs/ft/daemon/clone-ssh-passphrase.md`.
4. Read every file in `packages/tddy-host-service/src/askpass/`: `endpoint.rs`, `grants.rs`, `http.rs`, `outcome.rs`, `mod.rs`.
5. Read `host_prompts.rs` and `host_messages.rs`.
6. `grep` in `service.rs` for `add_host_key` and the prompt RPCs. Read `service/host_keys.rs`, `service/prompts.rs` and `service.rs:1-125` (the struct fields).
7. Read `host_prompt_stream.rs`. `grep` the `host_keypair.rs` API and `lib.rs`.
8. Read the agent-launch side: `launch_ports.rs`, `svc_ensure_project_available_for_start.rs`, `clone_planner.rs`, `clone_ssh_env.rs`.
9. `grep` for where `AskpassEndpoint::start`, `askpass:` and `InMemoryHostPromptRegistry::new` / `host_prompts:` are built. Then read the daemon wiring: `tddy-daemon/src/runtime/mount_host.rs`, `mount.rs`, `mount_host/open_shared.rs`, and `tddy-session-lifecycle/.../svc_askpass_wiring.rs`, `connection_service.rs`, `handler_state.rs`.
10. `grep` for `OpenSshVersion`. Read `tddy-spawn/src/clone_env.rs`, `tddy-askpass/src/main.rs` and `prompt_text.rs`.
11. `grep` for `ssh-add` and `SSH_ASKPASS` across the repo. Read the `RemoteShell` trait and `ExecRequest` (`tddy-remote-shell/src/lib.rs`), `pinned_agent.rs`, and the test fixtures `target_login_support/mod.rs` and `target_git_key_acceptance.rs`.
12. Read the PRD `docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md` and the changeset `docs/dev/1-WIP/2026-12-03-target-key-check.md` (lines 130-430). Read `target_start_agent.rs`.
13. Read the proto: `StartSessionRequest` fields, the `StartSession` / `StreamStartSession` RPC docs, `StartPhase`, `StartSessionEvent`, `StartKeepAlive`, `CloneProgress`. `grep` for keep-alive use. Read `tddy-session-files/src/attachment_progress.rs` and `tddy-agent-launch/src/start_keepalive.rs`.
14. Web: `StartPassphrasePrompt.tsx`, `useStartingHost.ts`, `tddy-web/src/app/HostStartPassphrasePrompt.tsx`. Traced `startingHostId` through `CreateSessionPane.tsx`, `useCreateSessionPaneState.tsx`, `useCreateSessionPlacement.ts`, `useCreateSessionAgentSelection.ts`, `useDerivedHostSelection.ts` and `selectableAgentOptions.ts`.
15. Cypress: `cypress/component/CreateSessionClonePassphraseAcceptance.cy.tsx` and `cypress/support/rpc/hostPromptFeed.ts`. The hosts-web hooks: `useHostPromptAnswer.ts`, `useHostPrompts.ts`, `hostPromptsSubscription.ts`, `HostPassphraseDialog.tsx`.
16. Tool paths:
    - `tddy-tool-engine/src/start_session_args.rs` (`CONTEXT_FILLED_FIELDS`, `StartContext`, `into_request`);
    - `tddy-daemon-rpc/src/exec_tool/project_home/port.rs`;
    - `tddy-agent-launch/src/conversation_start.rs` and `conversation_spawn_handler.rs`;
    - `grep` for `orchestrator_session_id:` setters and `orchestratorSessionId` in web sources;
    - `tddy-rpc` `Request::direct` and `RequestTransport`;
    - `svc_start_session_core/orchestrator_link.rs`;
    - every production builder of `StartSessionRequest {`.
17. Start path: `cli_branch_starts.rs:70-165`, the callers of `agent_to_launch`, `opencode_cli_spawn/resume.rs`, `start_task.rs:215-250` and `session_coordinate_handlers.rs:315-360`.
18. OpenSSH version probes: `grep` for `ssh -V` and `OpenSSH_`. Read `tddy-remote-shell/tests/one_ssh_spawn_site.rs`.
19. How stdin crosses each transport: `ssh.rs:70-120`, `coder.rs:405-470`, `coder/one_shot.rs:1-110`, and `recorded.rs` (no stdin use).
20. Code issues and TODOs:
    - `tddy-host-service/docs/code-issues/complexity-host-messages-unlock-and-add.md`;
    - five agent-launch code-issue headers;
    - TODOs: `2026-10-17-clone-passphrase-prompt-verification-gaps.md`, `2026-10-17-daemon-git-over-ssh-beyond-the-clone-...`, `2026-12-03-spawn-conversation-drops-the-target.md`, `2026-11-28-coder-target-no-ssh-agent-forwarding.md`, `2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md`, `2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`, `2026-10-01-subagent-end-races...`, `2026-09-06-loading-a-key-needs-a-privileged-socket-path.md`, `2026-09-06-ssh-agent-bounds-stop-at-the-conversation.md`.
21. Test doubles:
    - `tddy-agent-launch/tests/support/operator.rs` (the scripted operator) and `rig.rs`;
    - `tddy-host-service/docs/clone-askpass.md`;
    - `ssh_agent_add.rs:25-70`;
    - `host_private_key.rs` `read_private_key`;
    - where `StartPassphraseProvider` is wired.

---

### 2. Files inspected, with short verbatim excerpts

**`packages/tddy-agent-launch/src/target_git_key.rs`** (node 1, red)
- L36-46, `pub enum TargetGitKey { NotOverSsh, NoPassphrase { key }, InTargetAgent { key, agent }, AgentIdentity { agent } }`
- L53-81, `pub enum TargetKeyRefusal { NoKey{target,git_host}, PassphraseWithoutAgent{target,git_host,key}, NotLoaded{target,git_host,key,agent}, NoPublicHalf{target,git_host,key,agent} }`. `target: ShellAddress`.
- L83-88, `impl Display` is `todo!(...)`.
- L94-96, `pub fn status(&self) -> Status { Status::failed_precondition(self.to_string()) }`.
- L102, `pub fn git_ssh_host_of(git_url: &str) -> Option<String>` (`todo!`).
- L115-121, `pub async fn check_git_key_on_the_target(shell: &dyn RemoteShell, git_url: &str) -> Result<TargetGitKey, Status>` (`todo!`).
- L23-25 (module doc): "Nothing here starts an agent on the target, loads a key, or asks for a passphrase."
- L110-111: "On success, when an agent of the target's own was found, [`TDDY_AGENT_LINK`] is pointed at it."
- Unit test L182-199: the `NotLoaded` text must contain `"ssh-add /home/dev/.ssh/id_ed25519"`.

**`packages/tddy-agent-launch/src/target_start_agent.rs`**
- L89-97:
  ```rust
  // FIXME(#target-key 1/3): called from `start_cli_harness` and resume once green wires it.
  #[allow(dead_code)]
  pub(crate) async fn require_the_git_key_on_the_target(shell: &dyn RemoteShell, git_url: &str) -> Result<(), Status> { ... todo!(...) }
  ```
- L106-121, `agent_to_launch(kind, target, in_tmux)`.
- L127-142, `start_target_shell(req)`, which resolves through `shell_for_session_target(&target, &(self.user_resolver)(&req.session_token).unwrap_or_default(), self.coder_credentials.as_ref())`.

**`docs/ft/daemon/clone-ssh-passphrase.md`**
- L35-42 (How a clone gets its passphrase): "`SSH_ASKPASS` set to the `tddy-askpass` helper and `SSH_ASKPASS_REQUIRE=force` … The daemon raises the host prompt for the GitHub user whose session started the clone, waits for the encrypted answer, decrypts it in the daemon and returns it to the helper".
- L52, OpenSSH < 8.4 means the clone runs unprompted.
- L53: "The prompt expires after its 120-second lifetime".
- L83-86: a forwarded start has no overall deadline; a keep-alive every 5 s.
- L116-119 (known limit): "Only the clone a session start runs asks."

**`packages/tddy-host-service/src/askpass/endpoint.rs`**
- L20-25, `pub(super) struct Core { prompts: Arc<dyn HostPromptRegistry>, keypair: Arc<dyn HostKeypair>, grants: CloneGrants, answer_window_ms: AtomicU64 }`
- L28-32, `pub struct AskpassEndpoint { core: Arc<Core>, url: String, server: JoinHandle<()> }`
- L36-56, `pub async fn start(prompts, keypair) -> io::Result<Self>`. Binds `127.0.0.1:0`. `answer_window_ms` defaults to `PROMPT_TTL`.
- L69-71, `pub fn register_clone(&self, operator: &str) -> CloneGrant`
- L80-87, `pub async fn ask(&self, token, prompt_text) -> AskpassOutcome` and `pub async fn ask_reporting_rejection(...) -> AskpassReply`. Both are **public in-process entries**.
- L97-122, `Core::ask`: token → operator (`grants.operator_for`), else `Refused`. `classify(prompt_text)` must be `KeyPassphrase { key }`, else `Refused`. Then `prompt_for_answer(&operator, &key)`. Records `answered_keys` for `previous_answer_rejected`.
- L124-160, `async fn prompt_for_answer` (**private**):
  ```rust
  let prompt = self.prompts.issue(operator, PromptKind::SshKeyPassphrase, key, now_unix_ms());
  let Some(handoff) = self.prompts.awaited_answer(&prompt.prompt_id) else { ... return AskpassOutcome::Expired; };
  ... tokio::time::timeout(until_expiry.min(window), handoff).await ...
  let decrypted = tokio::task::spawn_blocking(move || keypair.decrypt(&ciphertext)).await;
  ... AskpassOutcome::Answer(Passphrase::new(plaintext)) / Refused("the answer could not be decrypted")
  ```

**`packages/tddy-host-service/src/askpass/grants.rs`**
- L44-63, `register(operator)` gives a token of two v4 UUIDs (64 hex).
- L67-69, `operator_for(token)`.
- L112-119, `impl Drop for CloneGrant` removes the token.

**`packages/tddy-host-service/src/askpass/outcome.rs`**
- L6, `pub struct Passphrase(Vec<u8>)`.
- L9, `pub(super) fn new`: it cannot be constructed outside `askpass`.
- L15, `pub fn as_bytes()`.
- L20-29, a volatile zero on drop.
- L31-35, `Debug` prints `Passphrase(<redacted>)`.
- L45-53, `enum AskpassOutcome { Answer(Passphrase), Refused(String), Expired }`.
- L57-62, `AskpassReply { outcome, previous_answer_rejected }`.

**`packages/tddy-host-service/src/askpass/http.rs`**
- L17-21, the route `PROMPT_PATH` (`POST /rpc/askpass.AskpassService/Prompt`), which calls `core.ask`.

**`packages/tddy-host-service/src/host_prompts.rs`**
- L28, `pub const PROMPT_TTL: Duration = Duration::from_secs(120);`
- L41, `pub type AnswerHandoff = oneshot::Receiver<Vec<u8>>;`
- L45-54, `enum PromptKind { SshKeyPassphrase, DesktopCredentials }`
- L58-72, `PendingPrompt { prompt_id, issued_for /* GitHub user */, kind, subject /* never a secret */, expires_at_unix_ms }`
- L89-146, `trait HostPromptRegistry { issue, pending, answer, awaited_answer, subscribe }`
- L158-167, `pub async fn answer_before_expiry(handoff, &prompt) -> Option<Vec<u8>>`. It is the shared "wait exactly as long as the prompt is answerable" helper, used by AddHostKey and screen-sharing.
- L170, `InMemoryHostPromptRegistry`.
- L226, `expires_at_unix_ms: now_unix_ms + PROMPT_TTL`.
- L277-279, an answer from another GitHub user gives `UnknownPrompt` and does not consume the prompt.

**`packages/tddy-host-service/src/host_prompt_stream.rs`**
- L60-110, `pump_host_prompts(prompts, keypair, daemon_instance_id, subscriber, tx)`. It replays `pending(&subscriber)` and then follows `subscribe()`, filtering on `prompt.issued_for != subscriber`.
- L138-149, the event carries `subject`, `host_public_key: published.spki_der`, `host_public_key_fingerprint: published.fingerprint`, `expires_at_unix_ms`, and an empty `offered_auth_methods`.

**`packages/tddy-host-service/src/host_keypair.rs`**
- L39-43, `PublishedKey { spki_der, fingerprint }`.
- L47-55, `trait HostKeypair { fn published(&self) -> Result<PublishedKey,String>; fn decrypt(&self, ciphertext:&[u8]) -> Result<Vec<u8>,String>; }`.
- L63, `FileHostKeypair`.
- L178, `spki_fingerprint` (`SHA256:`).

**`packages/tddy-host-service/src/service/host_keys.rs`** (AddHostKey)
- L44-49, routes to a peer by `daemon_instance_id` before anything else.
- L51, `let (github_user, os_user) = self.os_user_for_session(&req)?;`
- L82-94, `os_user_for_session`: `(self.user_resolver)(&req.session_token)` gives the GitHub user, then `config.os_user_for_github(&github_user)` gives the OS user.
- L96-117, `await_passphrase_answer`:
  ```rust
  let prompt = self.host_prompts.issue(&github_user, PromptKind::SshKeyPassphrase, &req.subject, now_unix_ms());
  let waiting = self.host_prompts.awaited_answer(&prompt.prompt_id);
  match waiting { Some(handoff) => answer_before_expiry(handoff, &prompt).await, None => None }
  ```
- L56-61, no answer gives `AddHostKeyOutcome::PromptExpired`.
- L119-144, `add_key_on_blocking_pool`, which calls `spawn_blocking(|| host_messages::unlock_and_add(keypair, adder, files, &os_user, &subject, &encrypted_answer))`.

**`packages/tddy-host-service/src/host_messages.rs`**
- L121-200, `pub(crate) fn unlock_and_add(keypair, adder: &dyn SshAgentKeyAdder, files: &dyn HostUserFiles, os_user, subject, encrypted_answer) -> AddHostKeyResponse`. Its steps:
  1. `read_private_key(files, os_user, subject)` (a local file read as the OS user);
  2. `keypair.decrypt(encrypted_answer)`;
  3. `locked.decrypt(&passphrase)` (`ssh-key` crate);
  4. `drop(passphrase)`;
  5. `adder.add_identity(os_user, &unlocked)` (the local agent wire protocol).
- L113, `const ANSWER_DID_NOT_UNLOCK`. A decrypt failure and a wrong passphrase are made indistinguishable (L147-157, the Manger-oracle rationale).

**`packages/tddy-host-service/src/ssh_agent_add.rs`**
- L30-36, `trait SshAgentKeyAdder { fn add_identity(&self, os_user, identity: &PrivateKey) -> Result<(), AgentAddFailure>; }`
- L41-43: "Speaking the protocol rather than shelling out to `ssh-add` is what lets the passphrase stay in this process".
- `WireProtocolAgentKeyAdder` resolves the socket with `WellKnownAgentSockets.socket_for(os_user)`, which is local only.

**`packages/tddy-host-service/src/service/prompts.rs`**
- L23-66, `stream_host_prompts_impl`: routed by `daemon_instance_id` first (L33-38). `subscriber = (self.user_resolver)(&req.session_token)` (L42-43). Spawns `pump_host_prompts`.
- L69-122, `answer_host_prompt_impl`: routed first (L80-85). `answered_by = (self.user_resolver)(...)`. `self.host_prompts.answer(&req.prompt_id, &answered_by, req.encrypted_answer, now)`.

**`packages/tddy-host-service/src/service.rs`**
- L66, `user_resolver: SessionUserResolver`
- L86, `host_prompts: Arc<dyn HostPromptRegistry>`
- L89, `host_keypair: Arc<dyn HostKeypair>`
- L93, `ssh_agent_key_adder`
- L96, `host_user_files`

`service/builders.rs`:
- L80, the default `InMemoryHostPromptRegistry::new()`;
- L129, `with_host_prompts`;
- L225-227, `pub fn host_keypair(&self) -> Arc<dyn HostKeypair>`;
- L231-233, `pub fn host_prompts(&self) -> Arc<dyn HostPromptRegistry>`.

**`packages/tddy-agent-launch/src/launch_ports.rs`**
- L135-137:
  ```rust
  /// Where a clone's `SSH_ASKPASS` helper asks for a key passphrase. `None` on a host without a
  /// daemon runtime, whose SSH clones are then given no helper.
  pub askpass: Option<Arc<tddy_host_service::askpass::AskpassEndpoint>>,
  ```
- L130, `pub user_resolver: SessionUserResolver`.
- `LaunchSessions` has **no** `HostPromptRegistry` field and **no** `HostKeypair` field.
- `LaunchHost` (L50-99) has no prompt method either.

**`packages/tddy-agent-launch/src/clone_planner.rs`**
- L23-41, `host_ssh_banner()`: local `Command::new("ssh").arg("-V")`, run once (`OnceLock`).
- L44-50, `PlannedClone { env, _grant: Option<CloneGrant>, unprompted_because }`.
- L138-151, `for_launch(launch, ...)` uses `launch.askpass.clone()` and `launch.user_resolver.clone()`.
- L180-197, the plan decision:
  - no askpass, or a URL that is not SSH: a plain clone;
  - a banner that does not parse, or `!supports_forced_askpass()`: `unprompted(...)` with "cannot ask for a key passphrase (needs >= 8.4)".
- L199-201:
  ```rust
  let operator = (self.user_resolver)(&self.session_token).ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
  let grant = askpass.register_clone(&operator);
  ```
- L205-216, no agent gives `unprompted`.

**`packages/tddy-agent-launch/src/clone_ssh_env.rs`**
- L59-67, `clone_ssh_env_for(resolver, os_user, askpass_program, grant)` gives `CloneSshEnv::new(askpass_program, &grant.url(), &grant.token()).agent_socket(socket)`.
- L93-100, `is_ssh_url`.
- L106-125, `resolve_askpass_path()` (`tddy-askpass` beside the exe).

**`packages/tddy-agent-launch/src/svc_ensure_project_available_for_start.rs`**
- L106-130, `clone_as_a_start_step`: `progress.begin_phase(StartStep::Clone)`, `planner.plan(git_url)?`, `backend.clone_repo(..., planned.env(), ...)`, `.map_err(|e| planned.explain_failure(e))`, `end_phase(Clone)`.
- L227, `planner: ClonePlanner::for_launch(self, ssh_command, &os_user_owned, session_token)`.
- L241-242: "No deadline: a clone is as slow as its repository and its network".

**`packages/tddy-spawn/src/clone_env.rs`**
- L87-120, `into_env()`:
  - `GIT_SSH_COMMAND="ssh -o AddKeysToAgent=yes -o ConnectTimeout=15 [-o BatchMode=yes]"` and `GIT_TERMINAL_PROMPT=0`;
  - when prompting: `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE=force` ("Without `force`, ssh calls its helper only when DISPLAY is set"), `TDDY_ASKPASS_TOKEN`, `TDDY_ASKPASS_URL`;
  - `SSH_AUTH_SOCK`.
- L125-147, `OpenSshVersion { major, minor }` with `parse(banner)` (needs the `OpenSSH_` prefix, so `dropbear` gives `None`) and `supports_forced_askpass()` (`>= 8.4`).

**`packages/tddy-askpass/src/main.rs`, `prompt_text.rs`**
- main L16-33: reads `argv[1]`, `TDDY_ASKPASS_URL` and `TDDY_ASKPASS_TOKEN`. Refuses `AskpassPrompt::Other`. `client::ask` prints the answer and a newline to stdout.
- prompt_text L15, `KEY_PASSPHRASE_PREFIX = "Enter passphrase for key '"`. L23-37, `classify` needs the text to end with `':`, with no control characters.

**Daemon wiring**
- `packages/tddy-daemon/src/runtime/mount_host/open_shared.rs:82-87`, one registry per daemon:
  ```rust
  let host_prompts: Arc<dyn tddy_session_lifecycle::host_prompts::HostPromptRegistry> =
      Arc::new(tddy_session_lifecycle::host_prompts::InMemoryHostPromptRegistry::new());
  ```
  It is stored in `Shared.host_prompts` (`runtime/mount.rs:51`).
- `mount_host.rs:80,94`: `HostServiceImpl::new(...).with_host_prompts(Arc::clone(host_prompts))`.
- `mount_host.rs:172-188`, `bind_askpass`: `AskpassEndpoint::start(Arc::clone(host_prompts), host_service_impl.host_keypair())`.
- `mount_host.rs:256`: `.with_askpass_endpoint(askpass_endpoint)`.
- `mount.rs:99-101`:
  ```rust
  let askpass_endpoint = self.bind_askpass(&shared, &served).await?;
  ... .build_session_host(&mut mount, &shared, &served, askpass_endpoint)?
  ```
- `mount_accounts.rs:17,47`: screen-sharing gets the same registry through `with_host_scope(..., Arc::clone(host_prompts))`.
- `tddy-session-lifecycle/src/connection_service/svc_askpass_wiring.rs:11-18`, `DaemonSessionHost::with_askpass_endpoint`, which sets `self.askpass = Some(endpoint)`.
- `connection_service.rs:284-286`, the field `askpass: Option<Arc<AskpassEndpoint>>`.
- `handler_state.rs:259`, `askpass: self.askpass.clone()` into `LaunchSessions`.
- The same `user_resolver` (`mount.user_resolver`) is given to `HostServiceImpl` (mount_host.rs:78,91) and to the session host (mount_host.rs:201).

**`packages/tddy-remote-shell/src/lib.rs`**
- L59, `DEFAULT_EXEC_DEADLINE = 60s`.
- L89-120, `ExecRequest { command, stdin: Option<Vec<u8>>, deadline }`, `.with_stdin(...)`, `.within(...)`.
- L263-330, `trait RemoteShell { address, agent_forwarding (default Off), exec, exec_observed, exec_streamed, interactive, read_file, write_file (bytes travel on stdin) }`.

**`packages/tddy-remote-shell/src/pinned_agent.rs`**
- L28, `pub const TDDY_AGENT_LINK: &str = "\"$HOME/.ssh/tddy-agent.sock\"";`
- L35-38, `command_with_pinned_agent` is `todo!`. It prefixes `SSH_AUTH_SOCK="$HOME/.ssh/tddy-agent.sock"; export SSH_AUTH_SOCK; <command>`.

**`packages/tddy-remote-shell/src/coder/one_shot.rs`** (stdin over Coder)
- L35-48, `stdin_lines` base64-encodes in 76-character lines.
- L50-87, `one_shot_command`. With stdin:
  ```
  stty -opost -echo ...; tddy_stdin=$(mktemp) ...; if head -c {sent} | base64 -d > "$tddy_stdin" && [ ... -eq {length} ]; then exec < "$tddy_stdin"; rm -f "$tddy_stdin"; ...
  ```
  The doc: "decoded into a file only its owner can read … the shell's stdin is then that file, unlinked before `command` runs."
- `coder.rs:441-455`, the stdin lines are written only after the start marker arrives, which is after echo is off.

**`packages/tddy-remote-shell/src/ssh.rs`**
- L75-86, `.stdin(Stdio::piped())`.
- L110-118, `child::run_to_end(..., request.stdin, ...)`.
- `child.rs:77-81` writes stdin and then drops it, giving EOF.

**`packages/tddy-remote-shell/src/recorded.rs`**
- It reports `command_head(&request.command)` (truncated, credentials scrubbed) and the stderr tail. It never reads stdin.

**`packages/tddy-agent-launch/tests/target_login_support/mod.rs:126-146`**: the fixture loads a key into the target agent like this:
```rust
write_executable(&askpass, "#!/bin/sh\nprintf '%s\\n' \"$TK_PASSPHRASE\"\n");
Command::new(the_tool("ssh-add")).arg(key)
  .env("SSH_AUTH_SOCK", self.agent_socket()).env("SSH_ASKPASS", &askpass)
  .env("SSH_ASKPASS_REQUIRE", "force").env("DISPLAY", "none").env("TK_PASSPHRASE", words)
  .stdin(Stdio::null())
```

**Proto, `packages/tddy-service/proto/session.proto`**
- L26, `rpc StartSession`. L36, `rpc StreamStartSession(StartSessionRequest) returns (stream StartSessionEvent);`
- L120-137, `StartPhase.Step { UNSPECIFIED=0, WORKTREE=1, SEMANTIC_INDEX=2, AGENT=3, CLONE=4 }`, `Boundary { BEGIN=1, END=2 }`.
- L590-602, `StartSessionEvent oneof { attachment_progress=1, result=2, phase=3, keep_alive=4, clone_progress=5, started=6, remote_call=7, worktree_ready=8, remote_call_activity=9 }`.
- L686-692:
  ```proto
  // Sent every few seconds while a start waits on something slow it cannot report progress on — a
  // clone blocked on the operator's SSH passphrase — so a forwarded stream ... stays open. Carries no result and ends nothing: consumers ignore it.
  message StartKeepAlive { string activity = 1; }
  ```
- In `StartSessionRequest` (starts at L704): `orchestrator_session_id = 45` (L899-905: "Set by the `StartSession` exec tool from its caller"), `orchestrator_daemon_instance_id = 46`, `session_role = 43`, `target = 50`, `forward_ssh_agent = 52` (L940-947).

**`packages/tddy-session-files/src/attachment_progress.rs`**
- L57-59, `pub struct AttachmentProgressSink { pub tx: Option<UnboundedSender<...>> }`. `discarding()` is the unary path.
- L86-108, `begin_phase`, `end_phase`, `keep_alive(activity)`.
- L111, `clone_progress`. L121, `remote_call`. L133, `remote_call_activity`. L147, `worktree_ready`. L170, `relay`.

**`packages/tddy-agent-launch/src/start_keepalive.rs`**
- L17, `START_KEEPALIVE_INTERVAL = 5s`.
- L20, `PROVISIONING_ACTIVITY = "provisioning"`. L24, `STARTING_ACTIVITY = "starting"`.
- L42-58, `with_activity_keepalive`.

**`packages/tddy-agent-launch/src/start_task.rs:229-237`**: the whole streamed start is wrapped:
```rust
let sink = AttachmentProgressSink::streaming(conn_progress_tx);
let started = with_activity_keepalive(&sink, START_KEEPALIVE_INTERVAL, STARTING_ACTIVITY, service.start_session_core_cancellable(req, &sink, cancel)).await;
```

**`packages/tddy-agent-launch/src/cli_branch_starts.rs:115-161`**, `start_cli_harness(kind, req, progress, os_user)`. Its order:
1. `start_request_with_work_item_files`;
2. `refuse_a_target_combination(req)?`;
3. `let target_shell = self.start_target_shell(req)?;`;
4. `agent_to_launch(...)`;
5. `refuse_an_unsupported_cli_session_start`;
6. `cli_start_prelude`;
7. `start_cli_harness_from_request` or the sandboxed variant.

It is called from `svc_start_session_core.rs:430`. Resume uses `opencode_cli_spawn/resume.rs:57` (`resumed_target_shell`) and L78 (`agent_to_launch`).

**Web**
- `packages/tddy-session-create-web/src/StartPassphrasePrompt.tsx`
  - L16-23, props `{ instanceId /* the daemon that is cloning */, active, sessionToken }`.
  - L28-36, `StartPassphraseProvider`.
  - L42-48, throws without a provider.
- `packages/tddy-session-create-web/src/useStartingHost.ts:6-17`:
  ```ts
  const startingHostId = input.isSplitCodebase ? input.codebaseDaemonInstanceId : input.agentHostInstanceId;
  ```
- `packages/tddy-session-create-web/src/CreateSessionPane.tsx:333-340`, `<StartPassphrasePrompt instanceId={startingHostId} active={submitting} sessionToken={sessionToken} />`.
- `packages/tddy-session-create-web/src/useCreateSessionPaneState.tsx`
  - L118-122, `useDerivedHostSelection(...)` gives `sessionDaemonInstanceId`.
  - L152-168, `useCreateSessionAgentSelection({... daemonInstanceId: sessionDaemonInstanceId ...})` gives `agentHostInstanceId`.
  - L316-321, `useStartingHost({ isSplitCodebase, codebaseDaemonInstanceId, agentHostInstanceId, daemons })`.
- `packages/tddy-session-create-web/src/useDerivedHostSelection.ts:24`, `const sessionDaemonInstanceId = selectedHostEntry?.parent ?? daemonInstanceId;`.
- `packages/tddy-session-create-web/src/useCreateSessionPlacement.ts:77-80`:
  ```ts
  // A derived host is chosen by its own id, but its session is started on its parent: the request carries the parent as `daemonInstanceId` and this host as its `target`.
  const sessionDaemonInstanceId = selectedHostEntry?.parent ?? daemonInstanceId;
  const sessionTarget = selectedHostEntry?.parent ? selectedHostEntry.target : undefined;
  ```
- `packages/tddy-session-create-web/src/useCreateSessionAgentSelection.ts:69`, `const agentHostInstanceId = hostRunningSession(daemonInstanceId, connectedInstanceId);`.
- `packages/tddy-session-create-web/src/selectableAgentOptions.ts:76-78`, `return requestedHost === "" ? connectedHost : requestedHost;`.
- `packages/tddy-session-create-web/src/startProgress.ts:26-52`, "Attachment progress and keep-alives change nothing". Only the `phase` and `cloneProgress` cases are handled.
- `packages/tddy-session-create-web/src/CreateSessionStartProgress.tsx:7`, `[StartPhase_Step.CLONE]: { name: "clone", label: "Cloning repository" }`.
- `packages/tddy-web/src/app/HostStartPassphrasePrompt.tsx`
  - L21-30, `useHostPromptAnswer(instanceId, active, sessionToken)`.
  - L33-46, `<HostPassphraseDialog hostId={instanceId} subject={prompt.subject} fingerprint={answering?.check.fingerprint ?? null} spkiDer={prompt.hostPublicKey} keyContinuity=... onSubmit=... onCancel=.../>`.
- `packages/tddy-web/src/app/rpc/appClientsPorts.tsx:48`, `<StartPassphraseProvider prompt={HostStartPassphrasePrompt}>`.
- `packages/tddy-hosts-web/src/useHostPromptAnswer.ts:82-92`:
  ```ts
  const client = useHostClient(HostService, instanceId);
  const feed = useHostPromptsFor(active ? instanceId : null, sessionToken);
  ```
  - L116-135, `verifyHostKey(instanceId, asked.hostPublicKey, asked.hostPublicKeyFingerprint)` derives the fingerprint from the key bytes. It does not trust the string.
- `packages/tddy-hosts-web/src/useHostPrompts.ts:45-80`, `client.streamHostPrompts({ sessionToken, daemonInstanceId: hostId }, { signal })`. It does **not** filter on `kind`.
- `packages/tddy-hosts-web/src/HostPassphraseDialog.tsx:124-140`:
  ```tsx
  data-testid={`host-passphrase-dialog-${hostId}`}
  <p ...>Passphrase for {subject}</p>
  <p ...>{hostId} is waiting to unlock {subject} and load it into its ssh-agent.</p>
  <HostKeyContinuityNotices hostId={hostId} fingerprint={fingerprint} .../>
  ```
  The test ids are `host-passphrase-input`, `-submit`, `-cancel` and `-failure`.

**Cypress**
- `packages/tddy-web/cypress/support/rpc/hostPromptFeed.ts`
  - L22-45, `HostPromptFrame { promptId, daemonInstanceId, kind?, subject, hostPublicKey, hostPublicKeyFingerprint, expiresAtUnixMs?, offeredAuthMethods? }`.
  - L56-81, `aHostPromptFeed()`: `handlers.streamHostPrompts` is an async generator that never returns and counts subscriptions.
  - L83-103, `raise(frame)` throws if nobody is subscribed. It builds a `HostPromptEvent` (default kind `SSH_KEY_PASSPHRASE`, expiry now + 60 s).
  - L105, `subscriptionCount()`.
- `packages/tddy-web/cypress/component/CreateSessionClonePassphraseAcceptance.cy.tsx` (194 lines)
  - L17, it mounts `HostStartPassphrasePrompt` directly (not the whole form).
  - L29-31, `CLONING_HOST="udoo"`, `KEY_ON_THE_HOST="/home/mantas/.ssh/id_rsa"`.
  - L37-45, `aCloningHost(feed, answers)` is `anInMemoryRpcBackend().implement(HostService, {...feed.handlers, answerHostPrompt})`.
  - L49-61, `mountStart` uses `mountWithRpc(withSelectedDaemon(<StartPassphrasePrompt instanceId active sessionToken/>, [{instanceId, label}]), backend)`.
  - L64-81, `waitForTheStreamToOpen`, then `feed.raise({...})`.
  - The seven `it`s:
    1. it shows the dialog by host and key;
    2. it subscribes to nothing when inactive;
    3. it encrypts under the host's key and sends to the cloning host, checking `answers[0].sessionToken` and decrypting with `hostKeypair.decrypt`;
    4. it clears once answered;
    5. it clears on cancel without sending;
    6. it clears when the start ends;
    7. it refuses when the pinned key changed (`hostKeyPins.pin`).
  - The support files are `../support/hostKeys` (`anRsaOaepKeypair`, `fingerprintOf`, `hostKeyPins`) and `../support/pages/hostsScreenPage` (`hostPassphraseDialogPage`).

**Tool start paths**
- `packages/tddy-tool-engine/src/start_session_args.rs`
  - L150-159, `CONTEXT_FILLED_FIELDS`: `session_token`, `project_id`, `on_branch_conflict`, `("orchestrator_session_id","the calling session")`, `("orchestrator_daemon_instance_id","the calling session's daemon")`.
  - L236-241, `StartContext`. L250-256, `into_request` sets `orchestrator_session_id: context.orchestrator_session_id`.
- `packages/tddy-daemon-rpc/src/exec_tool/project_home/port.rs:123-156`, `start_session`:
  - resolves `target` through `host_service.resolve_derived_host`;
  - `into_request(StartContext { ..., orchestrator_session_id: home_session_id.to_string(), orchestrator_daemon_instance_id: self.durable_instance_id.clone() })`;
  - sets `request.daemon_instance_id = resolved.parent_instance_id; request.target = Some(resolved.target);`;
  - calls `self.launch.begin_recorded_start(request, &self.os_user, ledger)`.
- `packages/tddy-agent-launch/src/conversation_spawn_handler.rs`
  - L83-107, `start_conversation(args_json)` gives `args.into_request(StartContext { session_token: self.account_access.session_token(), ..., orchestrator_session_id: self.orchestrator_session_id.clone(), ... })` and then `self.service.begin_recorded_start(...)`.
  - L15-81, the older `spawn_conversation(prompt, branch, base_ref)` uses `start_spawned_cli_child(SpawnedChild{...})`, not a `StartSessionRequest`.
  - `cli_branch_starts.rs:300-356`: `progress: &AttachmentProgressSink::discarding()`, `target: None`.
- `packages/tddy-agent-launch/src/conversation_start.rs:45-79`, `begin_recorded_start` calls `refuse_a_start_before_it_begins`, then `self.stream_start_session_at_session_coordinate(Request::direct(request))`.
- `packages/tddy-agent-launch/src/session_coordinate_handlers.rs:315-345`, `stream_start_session_at_session_coordinate`: `resolve_os_user(...)` first. A `PeerRoute::Forward` uses `forward_stream_start_session(slot, &peer_instance_id, &req)`, sending the whole request, so `orchestrator_session_id` travels.
- `packages/tddy-agent-launch/src/svc_start_session_core/orchestrator_link.rs:13-23`, `orchestrator_link_of(req)` gives `OrchestratorLink::of_request(&req.orchestrator_session_id, ...)`. It is recorded only. Nothing validates that the caller is that orchestrator.
- `packages/tddy-rpc/src/message.rs:13-40`, `RequestTransport { InProcess, LiveKit, UnixSocket, Pipe, Http, Grpc, Direct }`. `Request::direct` is at `types.rs:23`.

---

### 3. Findings

#### a. Clone-passphrase flow end to end, and what `LaunchSessions` would need

1. **Who issues the prompt.**
   - `AskpassEndpoint`'s private `Core::prompt_for_answer` does: `self.prompts.issue(operator, PromptKind::SshKeyPassphrase, key, now_unix_ms())` (`packages/tddy-host-service/src/askpass/endpoint.rs:127-129`).
   - `operator` is the **GitHub user** stored in the clone's grant (`grants.rs:44-63`, read at `endpoint.rs:98`).
   - The grant is made by `ClonePlanner::decide`: `let operator = (self.user_resolver)(&self.session_token)...; let grant = askpass.register_clone(&operator);` (`clone_planner.rs:199-201`).
   - `subject` is the key path parsed from ssh's prompt by `tddy_askpass::prompt_text::classify` (`endpoint.rs:104`, `prompt_text.rs:23-37`).
2. **How the daemon waits.**
   - It claims the handoff right after issuing: `self.prompts.awaited_answer(&prompt.prompt_id)` (`endpoint.rs:132`). The type is `AnswerHandoff = oneshot::Receiver<Vec<u8>>` (`host_prompts.rs:41`).
   - It then does `tokio::time::timeout(until_expiry.min(window), handoff)` (`endpoint.rs:136-145`). A timeout or a dropped sender gives `AskpassOutcome::Expired`.
   - AddHostKey uses the shared `answer_before_expiry(handoff, &prompt)` instead (`host_prompts.rs:158-167`). The askpass endpoint re-implements the same thing with an extra `answer_window` cap.
3. **How it decrypts.** `tokio::task::spawn_blocking(move || keypair.decrypt(&ciphertext))` (`endpoint.rs:148-149`), using `HostKeypair::decrypt` (`host_keypair.rs:55`, RSA-OAEP, `FileHostKeypair`). The result is wrapped in `Passphrase` (`outcome.rs:6-35`: zeroed on drop, redacted in `Debug`). A decrypt failure gives `Refused("the answer could not be decrypted")`.
4. **Timeout and TTL.**
   - `PROMPT_TTL = 120s` (`host_prompts.rs:28`). The expiry is stamped at `host_prompts.rs:226`.
   - The endpoint's `answer_window` defaults to the TTL (`endpoint.rs:46,58-65`).
   - The streamed start emits a `StartKeepAlive("starting")` every 5 s for its whole life (`start_task.rs:229-237`, `start_keepalive.rs:17,24`), so a forwarded stream survives the relay's 30 s idle timeout.
   - The Cypress feed stamps now + 60 s by default (`hostPromptFeed.ts:99`).
5. **Operator identity from the session token.**
   - `SessionUserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>` (`tddy-daemon-kernel/src/lib.rs:101`). It returns the GitHub user.
   - Clone: `(self.user_resolver)(&self.session_token)` (`clone_planner.rs:199`).
   - AddHostKey: `(self.user_resolver)(&req.session_token)` and then `config.os_user_for_github` (`service/host_keys.rs:82-94`).
   - Subscriber: `service/prompts.rs:42`. Answerer: `service/prompts.rs:87`.
   - One resolver instance is shared by the host service and the session host (`mount_host.rs:78,91,201`).
   - `LaunchSessions.user_resolver` exists (`launch_ports.rs:130`). `start_target_shell` already calls it (`target_start_agent.rs:138`).
6. **What `LaunchSessions` already holds.**
   - `pub askpass: Option<Arc<tddy_host_service::askpass::AskpassEndpoint>>` (`launch_ports.rs:135-137`).
   - It has **no** `HostPromptRegistry` handle and **no** `HostKeypair`. `LaunchHost` (`launch_ports.rs:50-99`) has no prompt capability either.
   - The endpoint's `Core { prompts, keypair, grants, ... }` is `pub(super)` (`endpoint.rs:20-25`). `prompt_for_answer` is private, and `Passphrase::new` is `pub(super)` (`outcome.rs:9`).
7. **Where it is constructed and wired.**
   - `tddy-daemon/src/runtime/mount_host.rs:172-188` `bind_askpass`: `AskpassEndpoint::start(Arc::clone(&shared.host_prompts), served.host_service_impl.host_keypair())`.
   - Called at `runtime/mount.rs:99`, then passed into `build_session_host` (`mount.rs:101`, `mount_host.rs:190-195`).
   - Installed with `.with_askpass_endpoint(askpass_endpoint)` (`mount_host.rs:256`, `tddy-session-lifecycle/src/connection_service/svc_askpass_wiring.rs:11-18`) into `DaemonSessionHost.askpass` (`connection_service.rs:284-286`).
   - Copied into each `LaunchSessions` at `handler_state.rs:259`.
   - The registry is one per daemon (`mount_host/open_shared.rs:82-87`), shared by `HostServiceImpl` (`mount_host.rs:94`) and screen-sharing (`mount_accounts.rs:47`). So a prompt the endpoint issues reaches `StreamHostPrompts` on the same daemon.
8. **Reuse options visible in code.**
   - **(i) Reuse the public API as it stands:** `askpass.register_clone(&github_user)` gives a `CloneGrant`, then `askpass.ask_reporting_rejection(&grant.token(), &prompt_text)` (`endpoint.rs:69-87`). This returns `AskpassReply { outcome: Answer(Passphrase) | Refused | Expired, previous_answer_rejected }`.
     - Constraint: `prompt_text` must classify as `Enter passphrase for key '<subject>':` (`prompt_text.rs:15,23-37`).
     - The subject becomes the text between the quotes. Spaces are allowed, so `"<key> on <target>"` would pass. The dev doc `packages/tddy-host-service/docs/clone-askpass.md` calls `ask` "the in-process entry".
   - **(ii) Add a public method** on `AskpassEndpoint` that wraps `Core::prompt_for_answer(operator, subject)` and skips the token and classify steps.
   - **(iii) Give `LaunchSessions` `Arc<dyn HostPromptRegistry>` and `Arc<dyn HostKeypair>`**, both available at `mount_host.rs:177-182`, and use `answer_before_expiry` plus `keypair.decrypt`. This needs a new `DaemonSessionHost` builder like `with_askpass_endpoint`.
9. **Gap in node 1's API for node 3.**
   - `check_git_key_on_the_target` returns `Result<TargetGitKey, Status>` (`target_git_key.rs:115-118`). The `TargetKeyRefusal` variant and its fields (`key`, `agent`) are flattened into a `FAILED_PRECONDITION` string (`status()` at L94-96).
   - The changeset says "Node 3 consumes `TargetKeyRefusal::NotLoaded`, which names the key path and agent socket" (`docs/dev/1-WIP/2026-12-03-target-key-check.md:406-407`). With the current signature node 3 cannot get that value without parsing the message. A typed result, or an inner function returning `Result<TargetGitKey, TargetKeyRefusal | Unreachable>`, would be needed.
   - `require_the_git_key_on_the_target` (`target_start_agent.rs:91-97`) also returns `Result<(), Status>`.
   - The stable link is pointed "On success, when an agent … was found" (`target_git_key.rs:110-111`). On a `NotLoaded` refusal the link may not have been refreshed, so an `ssh-add` would have to name `agent` explicitly (`SSH_AUTH_SOCK=<agent>`) rather than rely on `PinnedAgentShell`'s prefix (`pinned_agent.rs:30-38`).

#### b. AddHostKey: prompt → decrypt → use, and what is reusable

The sequence, in `packages/tddy-host-service/src/service/host_keys.rs`:
1. Route to a peer by `daemon_instance_id` (L44-49).
2. `os_user_for_session`, which gives (GitHub user, OS user) (L51, L82-94).
3. `await_passphrase_answer`: `host_prompts.issue(&github_user, SshKeyPassphrase, &req.subject, now)`, then `awaited_answer(&prompt_id)`, then `answer_before_expiry(handoff, &prompt)` (L96-117). `None` gives `PromptExpired` (L56-61).
4. `add_key_on_blocking_pool`, which calls `host_messages::unlock_and_add(keypair, adder, files, os_user, subject, encrypted_answer)` (L119-144).

`unlock_and_add` (`host_messages.rs:121-200`):
1. reads the private key file **on this host** as the OS user (`host_private_key::read_private_key`, L131);
2. `keypair.decrypt` (L135);
3. `ssh_key` `locked.decrypt(&passphrase)` (L159-170);
4. `drop(passphrase)` (L178);
5. `adder.add_identity(os_user, &unlocked)` into the **local** agent over the wire protocol (L181; `ssh_agent_add.rs:30-36,41-50`, socket from `WellKnownAgentSockets.socket_for(os_user)`).

| Reusable as a library | Tied to the local host and agent |
|---|---|
| `HostPromptRegistry::issue` / `awaited_answer` | `unlock_and_add` (`pub(crate)`) as a whole |
| `answer_before_expiry` (`pub`, `host_prompts.rs:158`) | `host_private_key::read_private_key`, a local file |
| `HostKeypair::decrypt` (`pub` trait) | `SshAgentKeyAdder` / `WireProtocolAgentKeyAdder`, the local agent socket |
| | `AddHostKeyResponse` mapping |
| | the `ANSWER_DID_NOT_UNLOCK` constant (`pub` crate-private, L113) |

There is **no** existing public "prompt and decrypt" helper. The two copies of "issue → claim → wait → decrypt" are `service/host_keys.rs:96-117` (wait only; decrypt happens inside `unlock_and_add`) and `askpass/endpoint.rs:124-160` (private). `tddy-screen-sharing/.../bridge_lifecycle.rs:28,32` uses `answer_before_expiry` and `PromptKind` as a third issuer.

The anti-oracle note matters for node 3: `host_messages.rs:137-157` makes "could not decrypt" and "wrong passphrase" indistinguishable to the caller.

There is an open code issue, `packages/tddy-host-service/docs/code-issues/complexity-host-messages-unlock-and-add.md`: 80 lines against a budget of 60, "unclaimed".

#### c. The web StartPassphrasePrompt slot

- **Which host it listens to.**
  - `CreateSessionPane.tsx:336-340` passes `instanceId={startingHostId}` and `active={submitting}`.
  - `useStartingHost.ts:12-14`: `isSplitCodebase ? codebaseDaemonInstanceId : agentHostInstanceId`.
  - `agentHostInstanceId = hostRunningSession(sessionDaemonInstanceId, connectedInstanceId)` (`useCreateSessionAgentSelection.ts:69`, `useCreateSessionPaneState.tsx:166`, `selectableAgentOptions.ts:76-78`).
  - `sessionDaemonInstanceId = selectedHostEntry?.parent ?? daemonInstanceId` (`useDerivedHostSelection.ts:24`; the same rule at `useCreateSessionPlacement.ts:77-80`).
- **On a derived host, the starting host is the parent daemon.** That daemon is the one the request is sent to (`daemonInstanceId = parent`, `target = derived`). It runs `start_cli_harness`, and its registry is the one the prompt would be issued on.
  - A target start cannot be split: `target` is refused with a split placement (`session.proto` doc, L926-933), so `isSplitCodebase` is false.
  - The tool path routes to the same daemon: `port.rs:148-150` sets `daemon_instance_id = resolved.parent_instance_id`.
- **How the prompt streams.**
  - `HostStartPassphrasePrompt` calls `useHostPromptAnswer(instanceId, active, sessionToken)` (`HostStartPassphrasePrompt.tsx:26-30`), which calls `useHostPromptsFor(active ? instanceId : null, sessionToken)` (`useHostPromptAnswer.ts:91`), which calls `client.streamHostPrompts({ sessionToken, daemonInstanceId: hostId })` (`useHostPrompts.ts:66-68`).
  - The daemon routes the stream to that host (`service/prompts.rs:33-38`) and replays pending prompts first (`host_prompt_stream.rs:71-75`).
  - There is no `kind` filter in `useHostPromptsFor`.
- **What the dialog shows** (`HostPassphraseDialog.tsx:131-140`):
  - "Passphrase for {subject}";
  - "{hostId} is waiting to unlock {subject} and load it into its ssh-agent." Here `hostId` is the **parent daemon id**. For a target key the wording would read "<parent daemon> is waiting to unlock <key> on <target> …". That is accurate only if the subject carries "on <target>", and "its ssh-agent" would be misleading.
  - `HostKeyContinuityNotices` shows the fingerprint: the **daemon's RSA prompt key** (`SHA256:` of SPKI, `host_keypair.rs:178`), derived in the browser from `hostPublicKey` (`useHostPromptAnswer.ts:116-135`). It is never the ssh key's fingerprint.
  - The test id is `host-passphrase-dialog-${hostId}`.
- **Cypress structure.** `CreateSessionClonePassphraseAcceptance.cy.tsx` mounts `HostStartPassphrasePrompt` alone, with `instanceId="udoo"`, under `withSelectedDaemon`. The in-memory `HostService` is `{...aHostPromptFeed().handlers, answerHostPrompt}`. The seven scenarios are listed in section 2.
- **How the feed is doubled.** `hostPromptFeed.ts` exposes `streamHostPrompts` as a never-ending async generator per subscriber. `raise(frame)` pushes a `HostPromptEvent` to all subscribers and throws if none are subscribed. `subscriptionCount()` pins "no stream when inactive". The frame defaults are kind `SSH_KEY_PASSPHRASE` and expiry now + 60 s.
- **Production wiring.** `tddy-web/src/app/rpc/appClientsPorts.tsx:48`. The create-web package's own Cypress uses a `NoPassphraseDialog` provider (`tddy-session-create-web/cypress/support/component.ts:28`).

#### d. Telling a form start from an agent-tool start

**There is no explicit caller-kind field.** The one field that separates them in practice is `StartSessionRequest.orchestrator_session_id = 45` (`session.proto:899-905`):
- The StartSession exec tool always sets it: `port.rs:140-146` uses `orchestrator_session_id: home_session_id`. It is listed in `CONTEXT_FILLED_FIELDS` (`start_session_args.rs:157`) and mapped in `into_request` (L255).
- `spawn_conversation`'s `start_conversation` always sets it (`conversation_spawn_handler.rs:93-100`). Both go through `begin_recorded_start` → `stream_start_session_at_session_coordinate(Request::direct(request))` (`conversation_start.rs:45-70`).
- The New-session form never sends it. There is no `orchestratorSessionId` in `tddy-session-create-web/src` or `tddy-web/src`. Its only occurrences are `SessionEntry` listing fixtures and the tool-field parity fixture `start-session-tool-fields.json`.
- Agent-tool starts are therefore exactly the starts with a non-empty `orchestrator_session_id` and a ledger. The field survives a peer forward because the whole request is sent (`session_coordinate_handlers.rs:340-345`).

Caveats:
- `orchestrator_session_id` is caller-supplied and not authenticated. It is recorded (`orchestrator_link.rs:13-23`) but not verified, so it is a policy signal, not a security boundary.
- An empty value does not prove the start came from the form. Other non-form starts send none:
  - the satellite operator start (`tddy-session-lifecycle/.../operator_session_starter.rs:55`);
  - `tddy-tools remote` (`tddy-tools/src/remote_cli.rs:265`);
  - `tddy-sandbox-app/src/daemon_client.rs:157`;
  - `tddy-terminal-rpc/src/pty_relay.rs:143`;
  - project-home ensure (`svc_ensure_project_home.rs`, `project_home_start_spec.rs`).
  None of these send `target` today (not exhaustively checked).
- `RequestTransport` cannot tell them apart. The tool uses `Direct` locally, but a forwarded start arrives as `LiveKit` for both form and tool (`tddy-rpc/src/message.rs:13-40`).
- Locally, `AttachmentProgressSink.tx.is_some()` separates streamed from unary starts. That is not caller kind, since both the form and the tools use the streamed path.
- The older `spawn_conversation(prompt, branch, base_ref)` uses `start_spawned_cli_child` with `target: None` and a discarding sink (`cli_branch_starts.rs:300-356`). `start_conversation` drops `target` entirely: `into_request` does not map it, per `docs/dev/todo/2026-12-03-spawn-conversation-drops-the-target.md`. **Today a `spawn_conversation` start cannot reach a target at all**, so the "must not prompt" case is only reachable via the StartSession exec tool, unless that TODO is fixed.
- **Resume** (`opencode_cli_spawn/resume.rs:57,78`) is unary `ResumeSession` with no form dialog. Node 1 runs the check there. Whether node 3 prompts on resume is not addressed in the PRD, which talks only of "A start from the New-session form".

#### e. Streamed start and progress events

- The form uses `StreamStartSession` (`session.proto:36`). Events are `StartSessionEvent` (L590-602). The sink is `AttachmentProgressSink` (`attachment_progress.rs:57-180`). The whole start runs inside `with_activity_keepalive(..., STARTING_ACTIVITY, ...)` (`start_task.rs:232-237`).
- **No event says "waiting on a passphrase".** The only related things are:
  - `StartKeepAlive { activity }` (`session.proto:686-692`), whose doc cites "a clone blocked on the operator's SSH passphrase". The activity strings used are `"provisioning"` and `"starting"` (`start_keepalive.rs:20,24`). The web ignores keep-alives (`startProgress.ts:26`).
  - `StartPhase.Step.STEP_CLONE = 4` (`session.proto:130`), which the form labels "Cloning repository" (`CreateSessionStartProgress.tsx:7`).
- The form does not learn of the prompt from the start stream. It shows the dialog only because `StartPassphrasePrompt` subscribes to `StreamHostPrompts` on the starting host while `submitting` is true (`CreateSessionPane.tsx:336-340`).
- For node 3 the start stream will show `StartRemoteCall` / `StartRemoteCallActivity` (events 7 and 9) for the `ssh-add` command, through `RecordedShell`. That reports `command_head(&request.command)` and the stderr tail, never stdin (`recorded.rs:14,157-204`).
- There is no `STEP_*` for "loading the key".

#### f. Existing `ssh-add` / askpass over a remote shell, and OpenSSH version

- **No production code runs `ssh-add` or an askpass on a target.**
  - Every `ssh-add` hit in `src/` is a comment, or `target_git_key.rs` (node 1: `ssh-add -l`, still `todo!`), or the expected refusal text.
  - The only `ssh-add` with `SSH_ASKPASS` and `SSH_ASKPASS_REQUIRE=force` is the test fixture `packages/tddy-agent-launch/tests/target_login_support/mod.rs:126-146`. It writes the script `#!/bin/sh\nprintf '%s\n' "$TK_PASSPHRASE"` (env-based, not stdin) and runs with `DISPLAY=none` and stdin set to null.
  - The daemon's local key add deliberately avoids `ssh-add` (`ssh_agent_add.rs:41-43`).
- **The transport carries stdin, but differently per transport.**
  - `ExecRequest.with_stdin` (`tddy-remote-shell/src/lib.rs:110-113`).
  - SSH and Local pipe it straight through and close it, giving EOF (`ssh.rs:82,115`, `child.rs:77-81`).
  - **Coder** base64-encodes it over the pty and **decodes it into a `mktemp` file on the workspace** (owner-only, `exec <` it, then `rm -f` before the command runs) (`coder/one_shot.rs:50-87`). It writes only after echo is off (`coder.rs:441-455`).
  - So on a Coder target the passphrase would briefly sit in a file under `/tmp`. That conflicts with the PRD's "never in argv, env or a file" (`PRD-2026-12-03-target-session-ssh-key.md:103-105`).
  - Coder's pty also merges stderr into stdout (`coder.rs:405-409`).
  - `write_file` exists (`lib.rs:311-332`, bytes on stdin) for placing a helper script that holds no secret.
- **The askpass helper must be a file.** `SSH_ASKPASS` names a program that receives the prompt as `argv[1]` (`tddy-askpass/src/main.rs:1,17`), so the stdin-reading helper must exist as an executable on the target. Nothing in the repo provides one.
- **Prompt text caveat** (OpenSSH behaviour, not in the repo; from OpenSSH source knowledge, unverified here):
  - ssh-add's prompt is `Enter passphrase for <file>: `, without `key '…'`. `tddy_askpass::prompt_text::classify` would treat it as `Other` (`prompt_text.rs:15,23-37`). That is irrelevant if the target uses its own helper, but relevant if `AskpassEndpoint::ask` is reused with a synthesized `Enter passphrase for key '…':` text.
  - On a wrong passphrase ssh-add asks again with `Bad passphrase, try again for <file>: `. A helper that reads stdin gets EOF, returns an empty line, and ssh-add gives up and exits non-zero.
  - With `SSH_ASKPASS_REQUIRE=force`, ssh-add calls the helper without `DISPLAY`. The helper inherits ssh-add's stdin.
- **OpenSSH version.** The only probe is **local**: `clone_planner.rs:23-41` (`Command::new("ssh").arg("-V")`, cached in a `OnceLock`). It is parsed by `tddy_spawn::clone_env::OpenSshVersion::parse` and checked with `supports_forced_askpass()` (`clone_env.rs:125-147`, `>= 8.4`). `clone_planner.rs` is whitelisted for this in `tddy-remote-shell/tests/one_ssh_spawn_site.rs:37-41`.
- **There is no probe of the target's OpenSSH version anywhere.** Node 1's check (`target_git_key.rs`, changeset L153-166) runs `ssh -G`, `ssh-keygen -y -P ''` and `ssh-add -l`, but no `ssh -V`.
- `OpenSshVersion::parse` could be reused on a target's `ssh -V 2>&1` output. A command string run through `RemoteShell::exec` does not trip `one_ssh_spawn_site`, which matches only `new("ssh")`-style expressions (L27-33).

#### g. Code-issue records and TODOs, by relevance

- **`packages/tddy-host-service/docs/code-issues/complexity-host-messages-unlock-and-add.md`.** `unlock_and_add` is 80 lines against a budget of 60, unclaimed. Relevant only if node 3 extracts a shared "prompt and decrypt" helper from `host_messages.rs` or `host_keys.rs`. Touching that function would make the PR responsible for it under the deferred-work rules.
- **`packages/tddy-agent-launch/docs/code-issues/`:**
  - `complexity-cli-branch-starts-start-cli-harness-from-request.md` (84 lines, unclaimed). Node 3's prompt hook sits in `start_cli_harness`, next to that function, in the same file.
  - `complexity-svc-ensure-project-available-for-start-...md` (still about 103 lines, unclaimed). Relevant only if the clone path is touched.
  - `complexity-opencode-cli-spawn-resume-resume-cli-harness.md` (83 lines). Relevant if resume gains prompt handling.
  - `complexity-remote-agent-launch-launch-on-target.md` (6 parameters against 5) and `oversized-file-remote-agent-launch.md` (623 lines against 500). Relevant if the `ssh-add` helper lands in `remote_agent_launch.rs`; better as a new module, as `target_git_key.rs` was.
- **`docs/dev/todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md`.** The clone prompt was never proven across a real LiveKit forward, a real remote host, or under the supervisor. The keep-alive across a forward is pinned only in-memory. A target prompt raised on a parent daemon that is a peer of the browser's daemon inherits the same unproven seam (prompt stream and answer routed by `daemon_instance_id`).
- **`docs/dev/todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md`.** Only the start's auto-clone asks. It names the open question node 3 also faces ("who is the operator" / "how long may this wait") and says background callers should fail readably rather than prompt, which matches the "agent tools fail fast" rule.
- **`docs/dev/todo/2026-12-03-spawn-conversation-drops-the-target.md`.** `spawn_conversation` ignores `target` (`conversation_spawn_handler.rs:82-106`; `into_request` does not map it). Node 3's fail-fast for `spawn_conversation` is moot until this is fixed. Its fix shape is to resolve the target, or refuse `INVALID_ARGUMENT`.
- **`docs/dev/todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md`.** This is the origin of `#target-key`: the stable `~/.ssh/tddy-agent.sock` link, and the tmux `update-environment` trap. It is background for why the key must be in the target's own agent.
- **`docs/dev/todo/2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md`.** `HostPromptEvent.offered_auth_methods` is always empty, and `hostPromptFeed.ts` still sets it. A minor cleanup touching the same feed and fixture.
- **`docs/dev/todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`.** A dropped `SshShell::exec` leaves the remote command running. If a start is cancelled while `ssh-add` waits, the remote `ssh-add` is not stopped on SSH targets (Coder has `RemoteGroupGuard`).
- **`docs/dev/todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md`.** This is about AddHostKey into the local agent on a supervised host. Not relevant to target `ssh-add`, which runs as the target login. It does show why the local `SshAgentKeyAdder` path cannot be reused.
- **`docs/dev/todo/2026-09-06-ssh-agent-bounds-stop-at-the-conversation.md`.** About the local agent probe. Not relevant.
- **`docs/dev/todo/2026-10-01-subagent-end-races-a-prompt-...md`.** About subagent prompt turns, not host prompts. Not relevant.
- **Node 1 changeset `docs/dev/1-WIP/2026-12-03-target-key-check.md`:**
  - L109 and L383: no prompt and no `ssh-add` in node 1.
  - L364-365: until node 3 a `NotLoaded` key is refused.
  - L406-407: node 3 consumes `TargetKeyRefusal::NotLoaded`.
  - L416-419: node 3 is blocked by node 1. "Its prompt is raised on this node's `NotLoaded` refusal, and its acceptance test starts a real target check."
- **PRD `docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md:100-107`.** It sets the subject `<key> on <target>`, `SSH_ASKPASS_REQUIRE=force`, a helper that reads one line from stdin, "never in argv, env or a file", and fail-fast for agent tools. L175-176 has the unchecked acceptance criterion for node 3. Nothing in the PRD mentions OpenSSH ≥ 8.4 on the target.

---

### Useful test infrastructure for node 3

- `packages/tddy-agent-launch/tests/support/operator.rs:22-51`: `an_operator_answering(answer, github_user, prompts, keypair)` subscribes to the registry and answers with `tddy_host_service::test_util::encrypt_for_host(&spki, answer)` on the operator's own identity. `prompts_raised()` returns the prompts seen.
- `tests/support/rig.rs:41-50` builds `AskpassEndpoint::start(prompts, keypair)` and `register_clone(OPERATOR="ada")`.
- `tests/target_login_support/mod.rs` provides `a_target_login()`: a temp HOME and `XDG_RUNTIME_DIR`, real `ssh-keygen`, `ssh-agent` and `ssh-add`, and a stand-in `ssh -G`. Its methods include `.with_key(name, Passphrase::Is(..))`, `.running_an_agent()`, `.whose_agent_holds(name)` and `.shell()`. The fingerprint helpers live in `tests/support/ssh_agent.rs:47-53` (`ssh-add -l`).
