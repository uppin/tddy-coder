# Initial discovery — 2026-12-19-target-key-unlock-in-start

Planning evidence for [the changeset](./2026-12-19-target-key-unlock-in-start.md). Deleted at wrap.

## Combined Conclusions

1. **The parking point.** A CLI start on a target settles the git key in
   `LaunchSessions::start_cli_harness` (`packages/tddy-agent-launch/src/cli_branch_starts.rs:163-190`)
   with `tddy_ssh_key::settle_git_key`, before `cli_start_prelude` — so **no session id exists
   yet**. A start made by an agent tool (`orchestrator_session_id` set) is given
   `PromptWait::MidSession` (600 s) by `start_prompting`
   (`packages/tddy-agent-launch/src/target_start_agent.rs:163-189`), with
   `PromptContext { session_id: None, .. }`.
2. **The deadline.** Every start runs under `StartDeadline::new(config.session_start_timeout())`
   (`svc_start_session_core.rs:177`, 600 s default). A 600 s prompt inside a 600 s deadline always
   loses to the deadline, and the deadline names the running step — none is begun for the key
   settle, so the message is `no step was running` (`start_deadline.rs:293`).
3. **Nobody sees the prompt.** `PassphraseNoticePublisher::issued`
   (`packages/tddy-session-lifecycle/src/passphrase_notices.rs:162-167`) publishes nothing for a
   prompt whose `context.session_id` is `None`, so an orchestrated start's prompt never reaches the
   inbox or the Desktop notice; only a browser already subscribed to `StreamHostPrompts` shows it.
4. **Cancel is ignored.** `start_cli_harness` is not handed the start's `CancellationToken`
   (`svc_start_session_core.rs:436`); `AskpassEndpoint`'s `OperatorPassphrase::ask`
   (`packages/tddy-host-service/src/askpass/operator_passphrase.rs`) waits for the prompt's TTL
   only. A dropped ask leaves its prompt answerable until it expires: the registry has no way to
   withdraw one (`HostPromptRegistry`, `host_prompts.rs:132-205`), though
   `PromptResolution::Cancelled` already exists.
5. **Loading is already tddy's own** — `ask_and_load` (`packages/tddy-ssh-key/src/settle.rs:65-157`)
   loads the answered key into the target's agent with `ssh-add -t` through the shell's streamed
   exec (`key_settle.rs:load_the_key`), the passphrase on stdin only. What is missing: (a) a target
   with **no agent at all** is refused `PassphraseWithoutAgent` and nobody is asked
   (`target_git_key.rs:check_the_key`, "Nothing here starts an agent on the target"); (b) **every**
   `KeyRefusal` text tells the operator to run `ssh-add <key> on the machine` (`key.rs:179-259`).
6. **Progress plumbing exists.** `AttachmentProgressSink::begin_phase/end_phase`
   (`tddy-session-files/src/attachment_progress.rs:86-94`) emit `StartPhase { step, boundary }`
   (`tddy-service/proto/session.proto:141-163`, steps 1-6). The deadline's `Relay` tracks the
   running step; the start ledger folds steps to `StartStep { step, status }`
   (`tddy-tool-engine/src/start_ledger/progress_fold.rs:96-117`) — what `spawn-conversation-status`
   shows an orchestrator. The web form lists steps from a `Partial<Record<StartPhase_Step, …>>`
   (`tddy-session-create-web/src/CreateSessionStartProgress.tsx:6-11`) and skips unknown ones.
7. **Master moved**: #1243 (`tddy-tools git-ssh` for every CLI session's own git) and #1246 (session
   pointers) do **not** touch the start-time settle; the `#key-unlock` stack is merged. Nothing in
   flight claims these files.

## Exploration 1 — parent-driven Read / Grep (2026-12-19)

Sequence:

1. Read the work item n125 from the orchestrator's queue store (`work-queue.yaml`) — the operator
   requirement, root cause and fix (a)-(d).
2. `cli_branch_starts.rs:95-230` — `start_cli_harness`: connection-key settle (l.132-150), git-key
   settle (l.158-190), `cli_start_prelude` after (l.195).
3. `target_start_agent.rs` whole — `start_prompting` (MidSession for orchestrated starts, session
   id `None` with the comment "The start's session does not exist yet"), `start_key_prompting`,
   `start_connection_key_prompting`, `settle_the_target_connection_key`.
4. `target_start_agent/tests.rs` — `NobodyAsked`, `a_form_start`, the prompting-choice tests.
5. `tddy-ssh-key/src/{prompt,settle,key,outcome,target_git_key,key_settle}.rs` — `PromptWait`
   (AtStart 120 s / MidSession 600 s), `ask_and_load` loop (MAX_PASSPHRASE_TRIES), the refusal
   texts, the agent probe candidates (`$SSH_AUTH_SOCK`, `$XDG_RUNTIME_DIR/{ssh-agent.socket,gcr/ssh,openssh_agent}`,
   `$HOME/.ssh/agent.sock`), `pin_the_target_agent` (`~/.ssh/tddy-agent.sock`).
6. `tddy-host-service/src/askpass/{endpoint,operator_passphrase}.rs`, `host_prompts.rs` (539
   lines; tests from l.413) — `issue_with`, `answer_of` bounded by expiry, lifecycle sink,
   no withdraw.
7. `tddy-session-lifecycle/src/passphrase_notices.rs` — session-less prompts publish nothing.
8. `start_deadline.rs` whole — `Relay::track`, `deadline_exceeded` message.
9. `svc_start_session_core.rs:120-468` — `start_here` (deadline), `start_here_body` (has `cancel`),
   dispatch `start_cli_harness(kind, &req, progress, os_user)` without it.
10. Grep `settle_git_key|start_key_prompting|…` — start (cli_branch_starts), resume
    (`opencode_cli_spawn/resume.rs:140`, `svc_resume_session.rs:148`).
11. Grep `ssh-add` in user-facing strings — only `tddy-ssh-key/src/key.rs`. Tests pinning the old
    text: `tddy-ssh-key/tests/settle_key.rs`, `tddy-agent-launch/tests/{target_connection_key,target_key_passphrase,target_git_key,target_agent_git_ssh}_acceptance.rs`,
    `tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs`,
    `tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs`.
12. `tests/target_key_passphrase_acceptance.rs` + `tests/target_login_support/mod.rs` — real
    `ssh-keygen`/`ssh-agent` throwaway login under `/tmp`, agent killed by recorded pid.
13. `tests/session_start_deadline.rs` — paused-clock deadline harness with stand-in starts.
14. `start_ledger.rs:67` / `progress_fold.rs` — ledger step shape.
15. `CreateSessionStartProgress.tsx`, `startProgress.ts`, `cypress/component/CreateSessionStartProgress.cy.tsx`.
16. `InMemoryShell` (`tddy-remote-shell/src/in_memory.rs`) — `answers`, `answers_when`, `streams`.
17. Deferred-work scan: `packages/{tddy-ssh-key,tddy-host-service,tddy-agent-launch,tddy-service,tddy-session-files,tddy-tool-engine,tddy-session-create-web}/docs/code-issues/`
    and `grep -rl -iE 'passphrase|key-unlock|ssh-agent|askpass|start deadline|host_prompts' docs/dev/todo/`.
