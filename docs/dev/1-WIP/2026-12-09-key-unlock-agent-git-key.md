# Changeset — `tddy-tools git-ssh`: an agent's git asks its session to unlock the key

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 5 — a new CLI entry point and a new toolcall request across tddy-tools, tddy-toolcall/core and agent-launch, a spawned real ssh, blocking semantics with cancel
**PR:** #1191 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-agent-git-key-initial-discovery.md](./2026-12-09-key-unlock-agent-git-key-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) | — Reference. n5 claims it. This node covers the *agent's* git, which the entry does not list. |
| `packages/tddy-tools/docs/code-issues/` (6), `packages/tddy-toolcall/docs/code-issues/` (1) | ✅ Checked at green: the subcommand lives in its own module (`git_ssh.rs`), so no recorded file grows. The one toolcall record (`oversized-file-listener`) is pre-existing debt; this PR adds only a dispatch arm and a builder there, and does not claim the record. |
| Convention: the supervisor carries no agent environment | ✅ **Held.** The daemon computes `GIT_SSH_COMMAND` (`session_git_environment_of`); `supervisor.yaml` is untouched. The spawn allowlist (`tddy-spawn`'s `SESSION_GIT_ENVIRONMENT_KEYS`) admits the non-secret routing entry beside `GITHUB_SOURCE_ENV`. |

## Affected packages

- **`tddy-tools`:**
  - new `git-ssh` subcommand, `src/git_ssh.rs`
  - ssh argv parsing (host, port, user)
  - the request
  - the waiting line
  - `exec ssh -o BatchMode=yes …`
- **`tddy-core` / `tddy-toolcall`:** the `ssh-key` request and response on the toolcall protocol,
  sibling of `github-token` (`request_ssh_key` over `dispatch_toolcall`; the `SshKey` listener verb
  beside `GithubToken`).
- **`tddy-agent-launch`:**
  - the session's `ssh-key` handler, sibling of `session_acting_identity`'s `github-token`
    handler
  - `GIT_SSH_COMMAND` in the daemon-computed local agent environment
- 🆕 **`tddy-spawn`:** `SESSION_GIT_ENVIRONMENT_KEYS` admits `GIT_SSH_COMMAND` — the spawn
  allowlist would refuse every session otherwise, since the daemon now computes the pair.
- 🆕 **`tddy-host-service` / `tddy-session-lifecycle` / `tddy-coder` / `tddy-cli-sessions`:** the
  binding the changeset's Green note names — the handler built in `DaemonSessionHost::session_identity`
  (owner, askpass endpoint, spawn backend, agent socket, configured lifetime), threaded through the
  host-socket registration (`RegisteredSession.ssh_key_handler`, `HostSessionService`'s `SshKey`
  method) and bound beside `github-token` in the coder's relay and the managed-workflow listener.

## Related documentation

- PRD: [2026-12-09-key-unlock-agent-git-key-prd.md](./2026-12-09-key-unlock-agent-git-key-prd.md)
- At wrap:
  - `docs/ft/daemon/clone-ssh-passphrase.md` (a new section, "An agent's own git")
  - `packages/tddy-tools/README.md`

## Responsibility

This PR owns **the agent's path to an unlocked key**: the wrapper, the request, the session-side
handler that settles the key for the session's owner, and the environment that routes git
through it.

Owned surface:

- `tddy-tools git-ssh [ssh args…]`, the `GIT_SSH_COMMAND` contract
- `tddy_tools::git_ssh::parse_ssh_destination(args: &[String]) -> Result<tddy_ssh_key::SshDestination, String>`.
  It returns n1's `SshDestination { host, options }`: the options git placed before the host are
  exactly what the settle's `ssh -G` needs to see the right identity (#1187).
- toolcall: `SshKeyRequest { host: String, options: Vec<String> }` and
  `SshKeyResponse { outcome: Ready | Refused { reason } | Expired | Cancelled }`. Neither type has a
  secret field. Also `request_ssh_key_from(source: &SessionTokenSource, host) -> SshKeyResponse`.
- `tddy-agent-launch`:
  - `SessionSshKeyHandler { owner, os_user, session_id, asker: Arc<dyn OperatorPassphrase>, loading: KeyLoading }`
    and its `answer(SshKeyRequest)`. It calls n1's `settle_key_for_ssh_host` over `OsUserShell`,
    with `PromptWait::MidSession`, `PromptContext { session_id, AgentGit }` and
    `KeyLoading { lifetime, site: DaemonHost { askpass } }`
  - `const AGENT_GIT_SSH_COMMAND`

## Boundaries

- **Uses n1's loader as it is.** It does not change the loader, the asker or the lifetime.
- **Uses n2's notification as it is.** It publishes nothing itself, because the registry issuing
  the prompt is what notifies.
- **Local sessions only.** A target agent's wrapper is n7's. Jailed sessions get the same handler
  through their relay. If the jail's network blocks the wrapper's socket, it is n7 or a todo; say so
  at red.
- **Not the daemon's own git (n5).** It does not start an agent and does not touch HTTPS.

## Placement

**Streak:** `#key-unlock` — n4 of 7
**Unit:** stack `agent-key-loader`, position 3 of 6 (n1 · n2 · **n4** · n5 · n6 · n7)
**Base:** `feature/key-unlock/prompt-inbox` (n2)
**Why stacked:** it calls n1's loader for real, and its waiting test needs n2's notification.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` agent-key-loader | `settle_key_for_ssh_host`, `OsUserShell`, `PromptWait::MidSession`, `PromptContext`, `KeyOperation::AgentGit`, `OperatorPassphrase`, `KeyLifetime`, `KeyLoading`, `KeySite`, `SshDestination` | the handler settles the key through them | change the loader, add a wait, or add an operation variant |
| `n2` prompt-inbox | `PENDING_PASSPHRASE` session notification for a prompt with a session | the "waiting is visible" test asserts it is published for this session | publish notifications or touch the inbox UI |

## Draft PR contract

The contract commit publishes the following. Each body is `// TODO(agent-git-key): implement`.

- **`tddy-toolcall` (`toolcall/ssh_key.rs`):**
  - `SshKeyRequest { host, options }`
  - `SshKeyResponse { Ready, Refused { reason }, Expired, Cancelled }`, tagged `outcome`
  - `trait SshKeyHandler`
  - `request_ssh_key(socket: Option<&Path>, &SshKeyRequest) -> SshKeyResponse`. It takes the
    `TDDY_SOCKET` path rather than pass 1's `SessionTokenSource`, because that type's `LocalGh`
    variant is about `gh` and has no socket.
  - `ListenerHandlers.ssh_key`. The listener dispatches the `ssh-key` verb to it at green.
- **`tddy-tools`:** `git_ssh::{GitSshArgs, parse_ssh_destination, run_git_ssh}`, and the
  `tddy-tools git-ssh` subcommand in `tddy-tools-cli`.
- **`tddy-agent-launch` (`session_ssh_key.rs`):**
  - `AGENT_GIT_SSH_COMMAND = "tddy-tools git-ssh"`
  - `agent_git_ssh_environment()`
  - `SessionSshKeyHandler { owner, os_user, session_id, backend, agent_socket, asker, loading }`,
    implementing `SshKeyHandler`.
  - Green adds the pair to `session_git_environment_of` and binds the handler beside the
    `github-token` handler: `SessionIdentity`, the host-socket registration and
    `ListenerHandlers`.
- **The failing tests** listed below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no. It needs n1's loader behaviour, which is exercised for real, and
n2's notification.
**Concurrent with:** n5 and n6, once n1 and n2 are green.
**Blocks:** n7, which reuses the wrapper and the request on targets.

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [x] The ssh argv parse: `-p`, `-l`, `user@host` and `-o` options. Exec the real ssh with the
      original arguments plus `-o BatchMode=yes`.
- [x] Send the request over the session's toolcall source (`TDDY_SOCKET` or the session pointer),
      and print one waiting line when the response is not immediate.
- [x] The handler: owner and OS user come from the session; the shell is `OsUserShell`; the wait
      is mid-session.
- [x] Put `GIT_SSH_COMMAND` in the local agent environment.
- [x] Readable failures: no session, refused, expired, cancelled.

## Technical changes

### State A

- An agent's git uses the user's own ssh with no askpass.
- A locked key gives `Permission denied (publickey)`.

### State B

As the PRD describes.

## Testing plan

| Level | What it covers |
|---|---|
| unit | argv parse |
| integration | a toolcall round trip with an in-memory asker |
| real-process acceptance | git, ssh, sshd and ssh-agent through the clone rig's support module, with the wrapper as `GIT_SSH_COMMAND` |

## Acceptance tests

**Status (green):** all pass. The operator approved them on 2026-12-09; they ran red at the
contract's `todo!` stubs, were re-verified red after the rebase onto n2's implemented base, and
pass at green (unit 4/4, CLI 4/4, acceptance 5/5).

| Test | File | Validates |
|---|---|---|
| `an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes` | `packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs` (real git, ssh, sshd, ssh-agent, the wrapper and the toolcall socket) | the full path: one prompt, the key in the agent, git completes |
| `the_owner_is_asked_for_ten_minutes_with_the_session_and_agent_git_context` | same (handler-level) | `MidSession`; `PendingPrompt.context = {session, AgentGit}` |
| `a_usable_key_goes_straight_to_ssh_without_a_prompt` | same | fast path |
| `a_cancelled_prompt_fails_the_agents_git_at_once` | same | `Cancelled`, nothing loaded |
| `the_local_agent_environment_routes_git_ssh_through_the_wrapper_and_carries_no_askpass` | same | env |
| `parses_host_port_and_user_from_git_ssh_arguments`, `options_the_caller_put_in_git_ssh_command_stay_with_the_destination`, `arguments_naming_no_host_are_refused` | `packages/tddy-tools/tests/git_ssh_unit.rs` | argv |
| `the_ssh_key_response_has_no_field_that_could_carry_a_secret` | same | wire shape (passes; it pins the shape) |
| `once_the_host_answers_ready_ssh_runs_in_batch_mode_with_gits_arguments` | `packages/tddy-tools-cli/tests/git_ssh_cli.rs` (the binary, a real toolcall listener, a stand-in `ssh`) | `exec ssh -o BatchMode=yes …` |
| `a_refused_key_exits_non_zero_with_the_hosts_reason_and_ssh_never_runs` | same | refusal |
| `with_no_session_to_ask_the_wrapper_fails_without_running_ssh` | same | no source |
| `a_slow_answer_prints_one_waiting_line_and_a_fast_one_prints_none` | same | the waiting line, after the grace only (no sleep: the host holds its answer until the line is read) |

**Reworded:** `waiting_prints_one_line…` is now `a_slow_answer_prints_one_waiting_line_and_a_fast_one_prints_none`
in the CLI suite. The request is unary, so the wrapper prints the line once the host has not
answered within a short grace (green picks the grace). It names the host and the inbox, because the
wrapper knows neither the owner nor the key. The pending notification itself is n2's and is tested
there.

The toolcall listener binds one socket path per process. So one test per test binary uses it: the
agent-launch full-path test. The CLI suite shares one listener that answers by destination host.

## Decisions & trade-offs

Operator decisions, 2026-12-09:

- Load the key into the agent.
- No plaintext or token reaches the agent's process tree.
- Block, and show a notice.
- The 10-minute mid-session wait.

Planner's choice: use the toolcall channel, because it is session-authenticated and per call. It is
the `github-token` precedent, so there is no new secret in the environment.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results

### /validate-changes (green, 2026-12-10)

- **Stack gate:** rebased onto `origin/feature/key-unlock/prompt-inbox` tip `f16ceff10` (one
  conflict, in `tests/support/rig.rs`: n2 renamed the rig's endpoint field and switched its
  constructor; the base's shape won, held in an `Arc` because the handler needs an owned asker).
  Leak check clean — `origin/<base>..HEAD` is this PR's six commits only. No deletions of
  parent-owned files.
- **Responsibility delivered** — no `todo!` stubs remain in any touched package.
- **Boundaries held** — the loader, the asker and the lifetime are used as n1 delivered them; the
  notification is published by n2's registry, not here; nothing touches HTTPS or the daemon's own
  git (n5); no target-session wrapper (n7).
- **Dependencies respected** — `settle_key_for_ssh_host`, `PromptWait::MidSession`,
  `PromptContext`/`KeyOperation::AgentGit`, `KeyLoading`/`KeySite::DaemonHost`, `SshDestination`
  are consumed, not implemented; no `PENDING_PASSPHRASE` publishing here.
- **Builds:** `cargo check --tests -p` all nine touched packages clean;
  `cargo clippy -p <each> -- -D warnings` clean; `cargo fmt --all --check` clean.
- **Tests:** the fifteen approved tests pass; package runs green for `tddy-toolcall`, `tddy-tools`,
  `tddy-agent-launch --lib` (469), `tddy-spawn`, `tddy-host-service`, `tddy-coder --lib
  tool_host_wiring`, `tddy-cli-sessions --lib`. Two pre-existing `session_acting_identity_tests`
  unit tests pinned the git environment as *exactly* the four commit pairs (and the Local gh
  source); they now pin the new shape with the `GIT_SSH_COMMAND` routing entry — the changeset's
  own Green step, not a weakening. Their names say so.

### Green notes worth keeping

- **git's ssh-variant probe** (verified against git 2.43's `connect.c`): for a `GIT_SSH_COMMAND`
  whose first word git does not recognise as ssh, git first runs the command with `-G <options>
  <host>`; exit 0 means the openssh variant (so a ported `ssh://` URL's port is passed), non-zero
  means `simple` and git dies with `ssh variant 'simple' does not support setting port` before the
  real connection. The wrapper therefore answers a `-G` probe by running ssh itself and never
  settles for one — a config query connects to nothing and must not prompt the owner. This is why
  the full-path acceptance test works without a `GIT_SSH_VARIANT` override.
- The waiting-line grace is 500 ms (`ANSWER_GRACE`): long enough that a local unix-socket round
  trip never beats it, short enough that a waiting operator sees the line at once.
- `request_ssh_key` maps every transport or unrecognised-answer failure to
  `SshKeyResponse::Refused` — ssh must not run, and the reason is the failure's own words. The
  response type never carries a secret, so this is the honest outcome, not a fallback.
- The handler maps `KeyRefusal::Unanswered` → `Expired`, `NotAnswered` → `Cancelled` (the operator
  declined the prompt — pinned by `a_cancelled_prompt_fails_the_agents_git_at_once`), and every
  other refusal to `Refused` with the refusal's own `Display`.
