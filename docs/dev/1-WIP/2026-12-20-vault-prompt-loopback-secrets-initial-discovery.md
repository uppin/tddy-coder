# Initial Discovery: A credential passphrase is accepted only from this machine (n1)

**Changeset**: [2026-12-20-vault-prompt-loopback-secrets.md](./2026-12-20-vault-prompt-loopback-secrets.md)
**Date**: 2026-12-20
**Passes**: 1 (the #vault-prompt whole-work discovery, copied whole)

## Combined Conclusions

The streak-wide conclusions below apply; this node's slice is named in its changeset's Responsibility.

## Exploration 1 — #vault-prompt whole-work discovery (copied in full)


**Changeset**: per node (copied into each node's `{slug}-initial-discovery.md`)
**Date**: 2026-12-20
**Passes**: 1 (more to come)

### Combined Conclusions

**State A, in one paragraph.** A session-serving operation that needs a locked SSH key asks its
owner through `OperatorPassphrase` → `AskpassEndpoint` → `HostPromptRegistry` (per daemon, owner =
GitHub user, single use, expiry, withdraw). The browser sees prompts per host over the LiveKit common
room (`StreamHostPrompts`, even for the serving daemon), encrypts the answer with Web Crypto RSA-OAEP
under the raising host's published key (secure origin only, pinned in localStorage) and sends
`AnswerHostPrompt`, which the daemon forwards to the owning peer; only the waiting consumer decrypts.
The credential vault is per daemon and per GitHub user (`SessionVaults`); every session read goes
through the sync `SessionVaultAccountStore`, where a closed vault is `AccountsError::Locked`. A start
fails `failed_precondition` on it (provider route) or pins `PinnedAccount::Refused` (identity), and the
github-token toolcall then repeats the refusal for the session's life. `UnlockVault`/`ResetVault` take
a plaintext passphrase over every transport (LAN HTTP, LiveKit), throttled by a per-login backoff in
the auth service. A peer daemon opens its own vault; the browser holds no unlock key for it.

**What the plan builds on** (operator decisions 2026-12-20 in the streak memory):
1. A per-call **loopback fact** does not exist: `RequestTransport::Http` carries no peer address,
   `axum::serve` has no connect info, `/rpc` is network-reachable by design. Desktop IPC is
   `InProcess` and the Desktop has no HTTP listener. Precedents for a per-call transport gate:
   `first_login_admission::is_this_desktops_window`, `mint_local_token` (UDS only).
2. The **store** must be served on same-origin `/rpc` + IPC (`useHttpClient`), not `useHostClient`
   (LiveKit). Its stream should carry resolutions (closes the withdrawn-prompt TODO).
3. The registry handoff carries ciphertext; plaintext local answers need a reply type change
   (`Encrypted | Plaintext | Declined`) for the three consumers (askpass endpoint, `host_messages`
   AddHostKey, screen-sharing desktop sign-in).
4. Peer prompts: `StreamHostPrompts`/`AnswerHostPrompt` already forward server-side with the
   operator's own token (Relay principals are refused). Forwarded streams die after 30 s idle →
   keepalive + re-subscription. No production RSA encrypt exists in Rust (`rsa` 0.9.10 is a dep;
   lift `test_util.rs::encrypt_for_host`). Pinning moves daemon-side.
5. Vault gate: async, before the CLI/tool dispatch in `start_here_body`, reusing `StartBounds`,
   `KEY_PROMPT_MARGIN`, orchestrator routing; new `STEP_VAULT_UNLOCK`. Open without a slot =
   `seal_pending` + `register` minus `add_unlock_slot`. The per-login backoff/throttle must be shared
   with `UnlockVault` (move it into tddy-credentials). The prompt answer is `Passphrase(Vec<u8>)` →
   UTF-8 → `SecretString`; a passphrase-carrying request joins the prost `skip_debug`/redacted Debug.
6. Mid-session: github-token (async, interactive; needs session id + re-resolution after unlock),
   work-item git tools and `DaemonStackTools` (sync under spawn_blocking → async pre-gate);
   `DaemonStackTools` sits in oversized `work_queue_tools.rs` → restructure first (operator).
   Trunk watch, PR status, schedules are background and never prompt.
7. Inbox: `PassphraseNotice`/`PassphraseOperation` and `PassphraseNoticePublisher` are SSH-specific
   (`KeyOperation`, hard-coded text) → generalise by prompt kind.
8. Debt to respect: add nothing to `tddy-credentials/src/vault.rs` (615 prod), `auth_service.rs`
   (1086), `host_prompts.rs` (616), `sessions.rs` (1498), `listener.rs` (868 prod),
   `session_acting_identity.rs` (753), `host.proto` (972) beyond the minimum — new modules instead.
   No live claims on anything in scope; no colliding open PR.
9. `UnlockVncVault` (vnc.proto) carries a plaintext passphrase but has **no Rust handler** — nothing
   to gate.

### Exploration 1 — parent-driven reads during the interview

**Sequence**
1. `docs/ft/daemon/session-auth.md` §70-180 — the credential vault: per-daemon, per-GitHub-user
   `auth_storage/credentials-<hex>.vault`, Argon2id passphrase KEK + per-lineage unlock slots,
   `vault_state` OPEN/LOCKED/UNINITIALIZED/NONE, `UnlockVault` / `ResetVault`, idle close.
2. `docs/ft/daemon/clone-ssh-passphrase.md` — the SSH key gate: settle → prompt the session owner
   (GitHub user) → encrypted answer → `ssh-add -t` as the OS user; `PromptWait` AtStart 120 s /
   MidSession 600 s / Within(deadline); 3 wrong answers fail; cancel withdraws.
3. `docs/ft/web/hosts-screen-add-key.md` — the prompt channel: `StreamHostPrompts` +
   `AnswerHostPrompt`, RSA-OAEP under the host's published key, fingerprint pinning in the
   browser, secure-origin requirement (no fallback), principal check (agent tokens refused).
4. `docs/ft/daemon/session-notifications.md` §55-95 — `PENDING_PASSPHRASE` inbox notice
   (`PassphraseNotice`: host, prompt id, operation, expiry, never the key path); Desktop native
   notification; Telegram declines.
5. `packages/tddy-service/proto/host.proto` — `HostPromptEvent` (prompt_id, daemon_instance_id,
   kind, subject, host_public_key, fingerprint, expires_at, session_id, operation),
   `HostPromptKind` {SSH_KEY_PASSPHRASE, DESKTOP_PASSWORD (retired), DESKTOP_CREDENTIALS},
   `HostPromptOperation`, `AnswerHostPromptRequest` (encrypted_answer).
6. `packages/tddy-host-service/src/host_prompts.rs` — `HostPromptRegistry` trait (issue,
   issue_with(PromptIssue), pending, answer(ciphertext), awaited_answer, withdraw, subscribe),
   `PromptKind`, `PendingPrompt{issued_for = GitHub user, context: Option<tddy_ssh_key::PromptContext>}`,
   `PromptLifecycleSink`, `answer_before_expiry`. Doc comment: the answer RPC "can be
   transport-restricted the way `mint_local_token` is".
7. `packages/tddy-ssh-key/src/prompt.rs` — `PromptWait`, `KeyOperation`, `PromptContext`,
   `PassphraseRequest`, `OperatorPassphrase` trait, `KeyPrompting::{FailFast, AskOperator}`.
8. `packages/tddy-host-service/src/askpass/operator_passphrase.rs` — `AskpassEndpoint` implements
   `OperatorPassphrase` by issuing an `SshKeyPassphrase` prompt and awaiting the decrypted answer.
9. `packages/tddy-credentials/src/sessions.rs` — `SessionVaults` (state, unlock, create, reset,
   reopen, forget, get, use_open), `VaultState`, `Retained`; unlock is per subject and hands back
   an `UnlockKey` slot.
10. `packages/tddy-accounts/src/vault_store.rs` — `SessionVaultAccountStore` is the sync choke point;
    `vault_for` maps `VaultState::Locked` → `AccountsError::Locked`. Sync `AccountStore` trait, so a
    waiting prompt cannot live inside it: the gate must run in the async caller before the read.
11. `packages/tddy-agent-launch/src/session_acting_identity.rs` — `SessionIdentityRefusal`
    (`Vault(Locked)` → "credential vault is locked on this daemon", `NoSignIn`, …),
    `SessionAccountAccess::{acting_identity, acting_token}` keyed by the session's `vault_key`
    (its session token). `session_provider_route.rs::status_of_refusal` maps Locked to
    `failed_precondition`.
12. `acting_token` callers: `tddy-session-lifecycle/.../svc_trunk_watch_wiring.rs:229`,
    `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs:135`,
    `tddy-daemon-rpc/src/exec_tool/work_queue_tools/github.rs:70`.
13. Web prompt consumers: `tddy-hosts-web/src/useHostPrompts.ts`, `useHostPromptAnswer.ts`,
    `HostDesktopOverlay.tsx`; component specs in tddy-web (create-session clone passphrase),
    tddy-hosts-web (add-key, desktop sign-in), tddy-session-web (pending passphrase).
14. `packages/tddy-web/docs/insecure-origin-constraints.md` — `requireSubtleCrypto()` has no
    fallback; LAN plain-http is "the normal way users reach it".
15. `daemon.yaml.production:21 web_host: "0.0.0.0"`; desktop/dev configs bind 127.0.0.1.
    `packages/tddy-web/docs/local-host-ipc.md` — Desktop reaches its own daemon over IPC; peers are
    reached by the browser over the LiveKit common room.
16. Memory: GitHub OAuth tokens change per login — no key derivation from them (the design derives
    nothing; the passphrase is the only key material).

**Findings**
- The prompt machinery is already kind-generic (DESKTOP_CREDENTIALS proves a non-SSH kind).
- The vault prompt's identity (`issued_for`) and the vault's subject are the same GitHub user.
- Today the browser talks to peers directly over LiveKit and encrypts per host; the operator's
  decision moves answering into a session-bound store on the serving daemon.

### Exploration 2 — deferred-work cross-check (Step 2b), Explore agent

**Sequence**: read `deferred-work/SKILL.md` + `references/planning-cross-check.md`; grepped
`docs/dev/todo/` (559 files) for vault/keyring/passphrase/askpass/host prompt/key-unlock/secure
origin/subtle/encryptForHost/pinning/loopback/localhost/unlock/NoSignIn/hook token (~60 hits, ~30
read); grepped `Claimed by` and `gh pr view`ed every claim; listed `packages/<pkg>/docs/code-issues/`
for every package in scope plus tddy-toolcall, tddy-daemon, tddy-askpass, tddy-session-lifecycle,
tddy-tool-engine, tddy-github, tddy-worktree-service; `gh pr list --state open --limit 60`.

**TODOs (verdicts)**
| Path | Gist | Verdict |
|---|---|---|
| `docs/dev/todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md` | feed sends only issued prompts; withdrawn/expired/cancelled dialogs stay up | during → resolvable in n1 (the store's stream carries resolutions) |
| `docs/dev/todo/2026-10-21-desktop-sign-in-pins-the-advertised-fingerprint.md` | desktop sign-in dialog pins the advertised string | answered by n3 (browser pinning removed) |
| `docs/dev/todo/2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md` | `HostPromptEvent` field 8 never populated | during (cheap `reserved 8;` while editing host.proto) |
| `docs/dev/todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md` | remaining gap = work-queue-tool-armed schedule fetch; stale claim #1193 (merged) | during |
| `docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md` | `DaemonStackTools` in oversized `work_queue_tools.rs` | during, possibly blocking for n4 (same plumbing); stale claim #1193 |
| `docs/dev/todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md` | no real cross-host LiveKit proof | during — peer path has the same gap; state it |
| `docs/dev/todo/2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md` | old sessions lack hook_token | during — same limit for mid-session vault via toolcall |
| `docs/dev/todo/2026-11-26-vault-rs-over-the-file-length-budget.md` | `tddy-credentials/src/vault.rs` 615 prod lines | during — add nothing to vault.rs |
| `docs/dev/todo/2026-09-24-keyring-store-deferred-oversized-file-splits.md` | auth.rs, attach.rs, config.rs, runtime.rs, build.rs over budget | during — a passphrase-carrying request must join `tddy-service/build.rs` prost `skip_debug` |
| `docs/dev/todo/2026-10-17-oversized-files-this-change-grew-by-wiring.md` | runtime.rs, CreateSessionPane.tsx, build.rs, coordinate_handlers.rs grew | during — minimal increments |
| `docs/dev/todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md` | toolcall listener.rs 868, resume.rs | during — github-token path dispatches through listener.rs |
| `docs/dev/todo/2026-10-05-keyring-sync-single-subject-only.md` | credential sync only with exactly one open vault | during (note) — a prompt unlock may open a second subject |
| `docs/dev/todo/2026-09-05-...-tauri-desktop-single-process-daemon.md` | cancelled IPC call never reaches the peer (abort=false) | during (n3 cancel semantics) |
| others (supervisor socket, desktop identity, telegram provider account, learned peer key never revoked, loopback-port channel matching, deaf-peer, os-user seams) | — | unrelated |

**Code issues touched (none claimed by a live PR)**: tddy-host-service `complexity-host-messages-unlock-and-add.md`, `oversized-file-host-tooling.md` (544);
tddy-agent-launch `complexity-svc-start-session-core-start-session-core.md` (842 lines, CC 49),
`complexity-svc-ensure-project-available-for-start-...md`, `complexity-svc-resume-session-...md`,
`complexity-cli-agent-steps-wire-session-agent.md`, `complexity-cli-agent-steps-resumed-wiring-...md`,
`complexity-tool-session-spawn-spawn-tool-session.md`, `oversized-file-remote-agent-launch.md` (613);
tddy-daemon-rpc `oversized-file-work-queue-tools.md` (527–529, restructure required),
`oversized-file-exec-tool-ports.md` (508), `complexity-exec-tool-ports-stream-execute-tool.md`,
`oversized-file-exec-tool-host-tools.md` (503), `complexity-project-coordinate-handlers-...md`;
tddy-daemon-auth `oversized-file-auth.md` (567); tddy-toolcall `oversized-file-listener.md` (868);
tddy-daemon `oversized-file-mount-host.md` (543), `complexity-mount-host-build-session-host.md`;
tddy-session-web `oversized-file-sessions-drawer-screen.md` (593), `oversized-file-session-main-pane.md` (512);
tddy-worktree-service `oversized-file-service.md` (698).
Never analysed (no code-issues dir): tddy-ssh-key, tddy-credentials, tddy-accounts, tddy-askpass,
tddy-desktop, tddy-tauri-rpc, tddy-hosts-web, tddy-client-web.

**Open PRs**: 27 open; none touches vault/prompt/passphrase/askpass/host keys/loopback. #1118/#1119
are udoo ssh-agent investigation docs only. key-unlock predecessors all merged (#1193, #1243, #1255,
#1266).

**Decision needed before n4's red phase**: the work-queue git trigger runs into
`oversized-file-work-queue-tools.md` — restructure node, narrower path, or consented deferral.

### Exploration 3 — vault call sites, the start key gate, the inbox notice (Explore agent)

**Sequence (abridged from the agent's 21 steps)**: `wc`/`ls` of tddy-credentials, tddy-ssh-key,
tddy-agent-launch; read `sessions.rs` 1-540, `vault/unlock.rs`, `sessions/open.rs`; grep
`UnlockVault|backoff|throttle` → `tddy-github/src/auth_service/vault.rs`, `vault/backoff.rs`,
`tddy-service/src/auth_redacted_debug.rs`, `vault.rs:200-243`, `secret.rs:87`; read
`start_key_unlock.rs`, `tddy-ssh-key/{prompt,outcome,lib,settle}.rs`, `target_start_agent.rs:150-418`,
`askpass/{endpoint,operator_passphrase}.rs`, `tddy-daemon runtime/mount_host/git_key_gate.rs`,
`host_prompts.rs:20-135`, `tddy-session-lifecycle passphrase_notices.rs`, `activity.proto:480-520`,
`host.proto:415-440`, `daemon-kernel session_notification.rs:195-240`, `svc_start_session_core.rs:100-477`,
`session_acting_identity.rs` (all), `session_provider_route.rs:1-175`, `cli_branch_starts.rs:35-270`,
`svc_session_identity_wiring.rs`, `svc_start_claude_cli_session.rs:30-80`, `opencode_cli_spawn.rs:120-145`,
`git_work.rs:110-160`, `work_queue_tools/github.rs:40-100`, `work_item_git_tools.rs`, `work_queue_tools.rs:320-365`,
`svc_trunk_watch_wiring.rs:195-260`, `github_pr_credentials.rs:60-110`, `work_queue/pr_status.rs:40-120`,
`tddy-toolcall listener.rs:89`, `session_ssh_key.rs:1-100`, `session.proto` StartPhase.

**Q1 — unlock internals, backoff, open-without-slot**
- `SessionVaults::unlock` (sessions.rs:305): Argon2 `CredentialStore::open_with_passphrase` (vault.rs:200)
  outside the lock → `admit` (470): `seal_pending` → `add_unlock_slot` (unlock.rs:160; 32-byte slot key,
  LRU-evicts past `MAX_UNLOCK_SLOTS = 16`, writes the file) → `register` → `OpenVaults::insert` (open.rs:60).
  A wrong passphrase is `VaultError::Locked` before any lock/slot; nothing changes.
- **Backoff lives in the auth service**: `tddy-github/src/auth_service/vault/backoff.rs` (3 free wrong
  tries, then 2 s doubling to 15 min, in memory per login, cleared on success), wrapped by
  `UnlockThrottle` (auth_service/vault.rs:35-83, also `Semaphore(2)` on derivations), a private field of
  `AuthServiceImpl` (auth_service.rs:80). **A prompt unlock that bypasses it is an unthrottled guessing
  path — it must share the throttle** (move `PassphraseBackoff` + `UnlockThrottle` down a layer, or route
  through it).
- Open-without-slot = new `SessionVaults` method mirroring `unlock` minus `add_unlock_slot`
  (`seal_pending` + `register` under `transitions`); idle TTL then governs lifetime.
- `UnlockVault` handler (auth_service/vault.rs:325-354): `SecretString::new` → `caller_login` →
  `check_passphrase_length` → `turn().await` → `allow(&login)` (ResourceExhausted "retry after N s") →
  `derive_off_the_executor(vaults.unlock)` → `record`; errors via `refused_by_the_vault` (logs login +
  error only). Request Debug hand-redacted (auth_redacted_debug.rs); `SecretString` Debug redacted.
- A prompt answer is `tddy_ssh_key::Passphrase(Vec<u8>)` (zeroed on drop) → needs UTF-8 → `SecretString`.

**Q2 — the SSH key gate at start**
- `StartKeyAsker` (start_key_unlock.rs:37-104) wraps `&dyn OperatorPassphrase`, progress sink, cancel,
  `expires_at`: leaves `KEY_PROMPT_MARGIN` 30 s; `begin_phase_about(StartStep::KeyUnlock, ..)`;
  `PromptWait::Within(min(ttl,left))`; `select!` against cancel → `Refused("the session start was
  cancelled")`, dropping the inner future fires the endpoint's `Withdrawal` guard; `end_phase` on Answer.
- `StartBounds{cancel, expires_at}` built in `start_here` (svc_start_session_core.rs:179-182).
- Only production `AskpassEndpoint::new(host_prompts, host_keypair)`: tddy-daemon
  `runtime/mount_host/git_key_gate.rs:28` → `installs.askpass` (svc_askpass_wiring.rs:16) →
  `LaunchSessions.askpass` (launch_ports.rs:136) → `start_key_asker` (target_start_agent.rs:308-320).
- `start_prompting` (target_start_agent.rs:162-190): AskOperator when operator + asker exist, else
  FailFast; an agent-tool start (`req.orchestrator_session_id`) uses MidSession and puts the
  orchestrator's session id in the context (inbox); a form start has `session_id: None` (feed only).
- `session.proto:141-158` `StartPhase.Step` has `STEP_KEY_UNLOCK = 7`; tool-engine
  `progress_fold.rs:101` maps `"key_unlock"`; session-driver `KEY_UNLOCK_STEP`.

**Q3 — start-flow vault reads (in order) and the gate's place**
Inside async `start_here_body` (svc_start_session_core.rs:206): provisioning (277) and the NoAgent
workspace path read no vault. `start_cli_harness` (cli_branch_starts.rs:115): (a) `start_target_shell`
→ Coder target `VaultCoderAccountSource::accounts_of` (coder_credential_source.rs:44-54, sync, Locked →
`CoderCredentialError::VaultLocked`) — **first vault read**; (b)(c) SSH gates; (d)
`start_cli_harness_from_request` → `session_route_sources_with_default` → `default_provider_account` →
Locked → `status_of_refusal` FAILED_PRECONDITION (sandboxed twin
svc_start_sandboxed_cli_harness_session.rs:67-76); (e) `opencode_cli_spawn.rs:138` `start_cli_route` →
`access.provider_account()`; (f) `opencode_cli_spawn.rs:229` `session_identity_in` → **Locked does not
fail; pins `PinnedAccount::Refused`** (session_acting_identity.rs:508-523; sandboxed jail_launch_steps.rs:98).
Tool-session path: tool_session_spawn.rs:69, :122. Sync pre-check `refuse_a_claude_cli_start_up_front`
(cli_branch_starts.rs:41-70).
**Gate placement**: one async `settle_vault` in `start_here_body` after the placement match and before
the CLI/tool dispatch (~line 442), only for AgentCli/tool launches, only when state is Locked. Reuse
`StartBounds`/`StartKeyAsker` shape and `start_prompting`'s orchestrator routing. Resume paths
(svc_resume_session.rs:243/251, opencode_cli_spawn/resume.rs:153/186,
svc_resume_sandboxed_cli_harness_session.rs:113/118) are not covered by it. A forwarded start
(`PeerRoute::Forward`, :111-116) runs `start_here` on the peer → the prompt is raised in the peer's registry.

**Q4 — mid-session vault reads**
- `SessionGithubCredential::github_token` (session_acting_identity.rs:698-730; trait at tddy-toolcall
  listener.rs:89): async, interactive; knows owner via `access.subject()`, **not the session id** (add
  it; `session_ssh_key.rs:37-50` holds owner + session_id + asker, MidSession, `AgentGit`). **Caveat:
  a start that found Locked pins `Refused`, so later calls repeat it even after an unlock** — must
  re-resolve on Refused-because-Locked.
- `git_work.rs:127-157` `project_token`/`project_push_token`: sync closures under `run_blocking`;
  owner via identity (work_item_git_tools.rs:226); session id on `ExecuteToolRequest` but not in
  `GitEnv`. Interactive → async pre-gate before `run_blocking`.
- `work_queue_tools/github.rs:69-80` `token()`: sync, inside spawn_blocking; `DaemonStackTools` has
  `caller_session_id` (work_queue_tools.rs:340), session token, vaults. Interactive.
- `svc_trunk_watch_wiring.rs:214-232`: sync, **background** trunk poller → never prompts.
- PR status (`work_queue/pr_status.rs:49`, `github_pr_credentials.rs:61-100`): display poll,
  degrades to `VAULT_LOCKED_REASON` → never prompts.
- `coder_credential_source.rs:42-60/149`: sync, subject only; start (3a) and Coder listing RPCs.
- Other `use_open` sites: account_linking.rs:177, credential_sync.rs:310, screen-sharing
  session_vault_target_store.rs:59, schedule_watch.rs:67-68, repoint_rpc.rs:127.

**Q5 — the inbox notice**
- activity.proto:483-511 `SessionNotification.passphrase = 14` (`PassphraseNotice`: daemon_instance_id,
  prompt_id, `PassphraseOperation` (1-7, mirrors `HostPromptOperation`), expires_at, resolved); source
  `PENDING_PASSPHRASE = 7` (575). Rust: daemon-kernel session_notification.rs:41/196 (`pub use
  tddy_ssh_key::KeyOperation`)/204-214; streams.rs:69/123-129; dto.rs:170/308/331.
- `PassphraseNoticePublisher` (session-lifecycle passphrase_notices.rs:74; `impl PromptLifecycleSink`
  161-239): no session id → nothing; maps GitHub user → OS user; texts hard-coded "waits for your SSH key
  passphrase" (254), "🔑 Session …" (299). Installed at tddy-daemon open_shared.rs:123.
- A vault variant needs: `PromptKind::VaultPassphrase`, `HOST_PROMPT_KIND_VAULT_PASSPHRASE = 4`
  (mapped at host_prompt_stream.rs:165), an operation that is not an SSH `KeyOperation` (generalise
  `PromptContext`/`PassphraseNotice` to carry the kind, or add vault operations), publisher text by
  kind, and a vault asker (`OperatorPassphrase` impl hard-codes `SshKeyPassphrase`, operator_passphrase.rs:18).

**Q6 — sizes (>500 bold)**: sessions.rs **1498**, vault.rs **871**, auth_service.rs **1086**,
auth_service/vault.rs **515**, vault_store.rs **793**, host_prompts.rs **616**,
session_acting_identity.rs **753**, opencode_cli_spawn.rs **544**, session.proto **1261**, host.proto
**972**, activity.proto **685**, tddy-toolcall listener.rs **1451**, work_queue_tools.rs **525**;
start_key_unlock.rs 104, svc_start_session_core.rs 477, cli_branch_starts.rs 415,
target_start_agent.rs 421, passphrase_notices.rs 316, svc_trunk_watch_wiring.rs 476, git_work.rs 486.

### Exploration 4 — transport, peer forwarding, RSA, web prompt consumers (Explore agent)

**Sequence (abridged, 25 steps)**: grep `mint_local_token`; read `local_token_tonic_adapter.rs`,
`local_token.rs`, `tddy-daemon/src/local_socket_server.rs`; grep `ConnectInfo|remote_addr|peer_addr|is_loopback`;
read `tddy-rpc/src/{types,message}.rs`, `tddy-connectrpc/src/router.rs`, `first_login_admission.rs:1-130`,
`tddy-daemon/src/server.rs:99-197`, `tddy-coder/src/web_server.rs:100-230`, `config.rs:495-525`;
`tddy-tauri-rpc/src/{multi_host,host}.rs`, `tddy-desktop/src-tauri/src/{daemon_host,ipc}.rs`;
`peer_routing.rs`, `multi_host.rs`, `daemon-kernel/src/peer_forwarding.rs`, `stream_relay.rs`;
`service/prompts.rs`, `service/peer_forwards.rs`, `host_prompt_stream.rs`; `service.rs:164-177`
(`operator_only`), `daemon-kernel/lib.rs:109-125` (`CallerPrincipal`), `session_identity.rs:25-115`;
`host_keypair.rs`, `test_util.rs:75-100`, `mount_accounts.rs:20-70`, `askpass/endpoint.rs`; web
`useHostPrompts.ts`, `useHostPromptAnswer.ts`, `encryptForHost.ts`, `hostKeyPinning.ts`,
`tddy-client-web/src/ports/clients.tsx:100-195`, `connections/registry.tsx`, the three `hostPromptFeed.ts`;
`auth_service.rs:390-440`, `auth.proto` UnlockVaultRequest.

**Findings**
- **Transport is stamped per call, never read from bytes**: `tddy-rpc/src/message.rs:12-41`
  `RequestTransport {InProcess, LiveKit, UnixSocket, Pipe, Http, Grpc, Direct}` in `RequestMetadata`
  (no remote address, no extensions). HTTP stamps `Http` at `connectrpc/router.rs:179-183`; Desktop
  IPC stamps `InProcess` (`tauri-rpc/multi_host.rs:120`, `host.rs:95`); the Desktop runs **no HTTP
  listener** (`daemon_host.rs:93-110`).
- **No HTTP peer address anywhere**: `web_server.rs:166-178` uses plain `axum::serve` (no
  `into_make_service_with_connect_info`), `handle_rpc` takes no `ConnectInfo`. A loopback check needs
  (a) connect info in `web_server.rs`, (b) extraction in `router.rs::handle_rpc`, (c) a loopback fact in
  `RequestMetadata` (new field or split variant — exhaustive matches e.g. `first_login_admission.rs:111`).
  `/rpc` is deliberately network-reachable (`advertise_url`, peers' `MintLiveKitToken`), so the check
  must be per call, not a bind change. No `X-Forwarded` handling exists.
- **Precedents**: `mint_local_token` is UDS-only structurally (`UdsConnectInfo.peer_cred`, else
  permission_denied; RpcService path `unimplemented`); `first_login_admission::is_this_desktops_window`
  is an exhaustive per-call transport gate (only `InProcess` true).
- **Peer forwarding**: `rpc_served_by_peer`/`stream_served_by_peer` (service/peer_forwards.rs) →
  `CommonRoom::forward_to_peer` over LiveKit to `daemon-<id>`, request re-encoded whole, **operator's
  token travels in the body** and is verified on the peer via the common-room `KeyDirectory`;
  `operator_only` refuses Agent and Relay principals (so the store must forward the operator token, not
  `mint_relay`). `StreamHostPrompts`/`AnswerHostPrompt` already forward server-side by
  `daemon_instance_id` (service/prompts.rs:30-37, 80-86).
  **Gap**: forwarded streams have a **30 s per-frame idle timeout** (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`);
  `StreamHostPrompts` has no keepalive → a forwarded prompt feed dies after 30 s idle. The aggregating
  store needs a keepalive frame or re-subscription.
- **RSA**: `FileHostKeypair` RSA-2048 PKCS#8 0600 (host_keypair.rs; built at `service/builders.rs:83` and
  `mount_accounts.rs:39`); production code only **decrypts** (`askpass/endpoint.rs:116`,
  `host_messages.rs:135`, screen-sharing `host_desktop_sign_in.rs:251`). **No production RSA-OAEP
  encrypt in Rust** — lift `test_util.rs:84-97 encrypt_for_host`; `rsa = "=0.9.10"`, `sha2` already deps.
  The registry handoff carries ciphertext; a locally answered plaintext needs either self-encryption or a
  handoff type change.
- **Web**: `useHostPromptsFor` → `useHostClient(HostService, hostId)`; in a browser **the only connection
  provider is LiveKit**, so even the serving daemon's prompts arrive over the common room; Desktop's
  `ipc` provider (`tddy-web/src/app/rpc/connections/localHost.ts`, 475) claims only the local host.
  Same-origin `/rpc` is reached via `useHttpClient`/`useHttpTransport` (`daemonTransport.ts`) — the
  store must be called there. Consumers: `HostAddKeyAction.tsx`+`HostPassphraseDialog.tsx`,
  `HostDesktopOverlay.tsx`+`HostDesktopSignInDialog.tsx` (call `encryptForHost` directly),
  `tddy-web/src/app/HostStartPassphrasePrompt.tsx`, `tddy-session-web/src/PendingPassphraseItem.tsx`.
  Cypress: HostAddKeyAcceptance 631, HostsScreenAddKeyAcceptance 487, HostDesktopSignInAcceptance 389,
  HostDesktopConnectAcceptance 746, CreateSessionClonePassphrase{Acceptance 194, Mount 171},
  SessionPendingPassphraseAcceptance 336; three `hostPromptFeed.ts` copies (FIXME on duplication).
- **`UnlockVault{session_token, passphrase, create}` takes plaintext over every transport** (LAN HTTP,
  LiveKit) with no transport gate (auth_service.rs:397-404).
- Sizes: host.proto 972, codegen generator.rs 1364, sessions.rs 1498, auth_service.rs 1086,
  host_prompts.rs 616, peer_forwarding.rs 368, router.rs 194, web_server.rs 382, message.rs 92,
  localHost.ts 475, useHostPromptAnswer.ts 188, hostKeyPinning.ts 221.
