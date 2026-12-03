# Changeset: A form start or resume asks for a target key's passphrase and loads it into the target's agent

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — three crates and one web package; a spawned-process seam (`ssh-add` on a target, over the transport's pipes) with a secret on stdin; a prompt wait bounded by its TTL, with retries
**Stack**: `#target-key` 3/3 — PR #1104, branch `feature/target-key/key-passphrase`, base `feature/target-key/forward-agent-checkbox` (n2)

## Initial Discovery

[2026-12-03-target-key-passphrase-initial-discovery.md](./2026-12-03-target-key-passphrase-initial-discovery.md)

## Prerequisites

### ⚠ DURING — `packages/tddy-host-service/docs/code-issues/complexity-host-messages-unlock-and-add.md`

`unlock_and_add` is 80 lines against a budget of 60, unclaimed. This node does **not** touch it:
the new public entry wraps `askpass/endpoint.rs`'s own `prompt_for_answer`.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-cli-branch-starts-start-cli-harness-from-request.md`

84 lines, unclaimed. The start's prompting choice is one call in `start_cli_harness`, next to
#1102's key check. `start_cli_harness_from_request` is not grown.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-opencode-cli-spawn-resume-resume-cli-harness.md`

83 lines. The resume's call is the one #1102's wiring adds, given a prompting choice. No new
branch goes into it.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`

Nothing is added to `remote_agent_launch.rs`. `ssh-add` on the target lives in the new
`target_key_passphrase.rs`.

### ⚠ DURING — [`2026-10-17-clone-passphrase-prompt-verification-gaps.md`](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md)

The clone prompt was never proven across a real LiveKit forward. A target prompt raised on a parent
daemon that is a peer of the browser's daemon inherits the same unproven seam. Recorded, not fixed
here.

### ℹ ANSWERED — [`2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md`](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md)

For target sessions:
- **who is the operator:** the session token's GitHub user;
- **how long may this wait:** the prompt TTL, with at most three tries;
- **who must not be asked:** agent-tool starts, which fail readably.

The entry's daemon-host git is unchanged.

### — Unrelated

[`2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`](../todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md):
`ssh-add` here is a streamed exec that ends when its stdin closes, so it is never left waiting on a
cancelled start.

## Affected Packages

- `tddy-host-service` — `AskpassEndpoint::ask_operator`; `Passphrase::from_plaintext` for doubles
- `tddy-agent-launch`:
  - `target_key_passphrase` (`ssh-add` on the target, the retry loop);
  - `settle_the_git_key_on_the_target`;
  - the start's and resume's prompting choice
- `tddy-session-web` — the passphrase slot, mounted while a resume is in flight

## Related Feature Documentation

- [PRD-2026-12-03-target-session-ssh-key.md](../../ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md) — § What's Changing 5 (node 3)
- [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md) — same dialog, different host

## Summary

A start from the New-session form, or a resume from the sessions pane, on a target whose key has a
passphrase and is missing from the target's own agent:
1. raises the passphrase prompt for the operator, with subject `<key> on <target>`, in the dialog the
   form already shows;
2. loads the key into that agent with `ssh-add` on the target, the passphrase travelling only on
   that command's stdin;
3. then carries on.

A wrong passphrase is asked for again, saying the previous one was rejected, up to three tries.

A start by an agent tool (non-empty `orchestrator_session_id`) is never asked: it fails at once with
#1102's refusal.

## Background

#1102 refuses such a start, naming `ssh-add <key>` on the target as the fix. This node turns that
refusal into a question for the operator who is looking at the form, the only place they could
answer it without logging into the target.

## Scope

- [ ] `AskpassEndpoint::ask_operator(operator, subject) -> AskpassOutcome` (public, no clone grant, no ssh prompt text)
- [ ] `target_key_passphrase::add_key_on_the_target(shell, key, agent, passphrase)`:
  - an owner-only askpass helper with no secret in it;
  - `ssh-add` run through `exec_streamed`, with the passphrase on stdin only;
  - a wrong passphrase reported as `WrongPassphrase`
- [ ] `target_key_passphrase::unlock_with_the_operator(shell, refusal, operator, asker)`: up to
      `MAX_PASSPHRASE_TRIES = 3`; the subject says the previous answer was rejected; an unanswered
      prompt or a third rejection is refused naming the key and the target
- [ ] `KeyPrompting::{FailFast, AskOperator}` and `settle_the_git_key_on_the_target(shell, git_url, prompting)`
- [ ] Start: `AskOperator` when `orchestrator_session_id` is empty, otherwise `FailFast`. Resume: always `AskOperator`
- [ ] Sessions pane: `StartPassphrasePrompt` mounted for the session's host while a resume is in flight

**Out of scope:**
- a new prompt kind or dialog wording (the subject carries `<key> on <target>`);
- daemon-host git beyond the clone;
- `spawn_conversation` targets (see [`2026-12-03-spawn-conversation-drops-the-target.md`](../todo/2026-12-03-spawn-conversation-drops-the-target.md)).

## Technical Changes

### State A (on the base: #1102 green, plus n2)

- `check_git_key_on_the_target` refuses a locked key that the target's agent lacks with
  `TargetKeyCheckFailure::Refused(TargetKeyRefusal::NotLoaded { target, git_host, key, agent })`,
  and has pointed `~/.ssh/tddy-agent.sock` at `agent`.
- Start and resume fail with it (`require_the_git_key_on_the_target`).
- `AskpassEndpoint` asks only for a clone helper's token and ssh prompt text
  (`askpass/endpoint.rs:78-87`). `Passphrase::new` is `pub(super)`.
- The sessions pane's resume (`useSessionsDrawerPaneActions.ts:91-113`) shows no passphrase dialog.

### State B (Target)

- **`tddy-host-service`**
  - `AskpassEndpoint::ask_operator(&self, operator: &str, subject: &str) -> AskpassOutcome`
    issues an `SshKeyPassphrase` prompt for `operator` with `subject`, waits, and decrypts. It is
    `Core::prompt_for_answer`, made reachable.
  - `Passphrase::from_plaintext(Vec<u8>)` is public, for doubles and for this crate's callers. It
    stays zero-on-drop and redacted.
- **`tddy-agent-launch::target_key_passphrase`** (new module)
  - `#[async_trait] pub trait OperatorPassphrase { async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome; }`,
    implemented for `AskpassEndpoint` by `ask_operator`.
  - `pub enum TargetKeyAddFailure { WrongPassphrase, Failed(String) }`.
  - `pub async fn add_key_on_the_target(shell, key, agent, passphrase) -> Result<(), TargetKeyAddFailure>`:
    - `write_file("$HOME/.ssh/tddy-askpass-stdin", "#!/bin/sh\nIFS= read -r line\nprintf '%s\\n' \"$line\"\n", OwnerOnly)`,
      where `$HOME` is read once on the target;
    - `exec_streamed("chmod 700 <helper> && SSH_AUTH_SOCK=<agent> SSH_ASKPASS=<helper> SSH_ASKPASS_REQUIRE=force DISPLAY=tddy ssh-add <key>")`;
    - write `passphrase + "\n"`, close stdin, read the exit status and stderr. `Bad passphrase`
      means `WrongPassphrase`; any other non-zero exit means `Failed(stderr tail)`.
  - `pub const MAX_PASSPHRASE_TRIES: usize = 3;`
  - `pub async fn unlock_with_the_operator(shell, refusal: &TargetKeyRefusal, operator, asker) -> Result<(), Status>`:
    - only for `NotLoaded`; every other refusal is returned as its own status;
    - asks with subject `<key> on <target>`, then `<key> on <target> (the previous passphrase did not unlock it)`;
    - `Expired` means `FAILED_PRECONDITION` "nobody answered the passphrase for <key> on <target>",
      followed by #1102's fix text;
    - a third rejection means `FAILED_PRECONDITION` naming the key, the target and the three tries.
- **`tddy-agent-launch::target_key_passphrase`**, also public so the acceptance suite drives it:
  - `pub enum KeyPrompting<'a> { FailFast, AskOperator { operator: &'a str, asker: &'a dyn OperatorPassphrase } }`.
  - `pub async fn settle_the_git_key_on_the_target(shell, git_url, prompting) -> Result<(), Status>`.
    A forwarding shell is skipped (#1102). It runs the check: `Refused(NotLoaded)` with `AskOperator`
    unlocks it and checks again; anything else is the check's status.
- **`tddy-agent-launch::target_start_agent`**
  - `pub(crate) fn start_key_prompting(req, operator, asker) -> KeyPrompting` is `FailFast` when
    `req.orchestrator_session_id` is non-empty, or when there is no askpass endpoint or no operator.
- **Wiring.** `start_cli_harness` and resume call `settle_the_git_key_on_the_target` where #1102 calls
  `require_the_git_key_on_the_target`. Resume uses `AskOperator` with the token's GitHub user.
- **`tddy-session-web`**
  - `useSessionsDrawerPaneActions` tracks `resuming: { sessionId, hostInstanceId } | null`.
  - The pane mounts `<StartPassphrasePrompt instanceId={hostInstanceId} active sessionToken />`
    while it is set, through the slot `sessionSeams.test.ts` requires.

### Delta (What's Changing)

#### tddy-host-service
- `src/askpass/endpoint.rs`: `ask_operator`.
- `src/askpass/outcome.rs`: `Passphrase::from_plaintext`.

#### tddy-agent-launch
- New: `src/target_key_passphrase.rs`.
- `src/target_start_agent.rs`: `KeyPrompting`, `settle_the_git_key_on_the_target`, `start_key_prompting`.
- `src/cli_branch_starts.rs` and `src/opencode_cli_spawn/resume.rs`: the call.

#### tddy-session-web
- `src/useSessionsDrawerPaneActions.ts` and the pane that renders it: the resume slot.

## Implementation Milestones

- [x] `ask_operator` (host-service unit test green)
- [x] `add_key_on_the_target` against a real target login (acceptance green)
- [ ] `unlock_with_the_operator`: retries, expiry, the rejection subject (acceptance green)
- [ ] `settle_the_git_key_on_the_target` + `start_key_prompting` (unit green)
- [ ] Start and resume wiring (second red cycle: a start and a resume over a target login with an
      answering operator)
- [ ] The sessions-pane resume slot (Cypress green)

## Testing Plan

- **Rust acceptance** (`packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs`):
  - real OpenSSH tools in #1102's `tests/target_login_support` throwaway login;
  - an operator double implementing `OperatorPassphrase`, recording every subject it was asked and
    answering from a script.
  - "The passphrase never leaves stdin" is proven by recording every command the shell ran and every
    file under the target home after the add. None may contain the passphrase.
- **Unit**: `start_key_prompting` (`target_start_agent_tests.rs`); `ask_operator` against the
  in-memory registry and the test keypair (`tddy-host-service`).
- **Cypress component**: `tddy-session-web`'s resume, over `aSessionServiceBackend` whose
  `resumeSession` stays pending. A recording `StartPassphraseProvider` shows which host and token the
  prompt was mounted for.

## Acceptance Tests

### tddy-agent-launch — `tests/target_key_passphrase_acceptance.rs`
- `a_key_missing_from_the_targets_agent_is_loaded_with_the_operators_passphrase`
- `the_passphrase_reaches_the_target_on_stdin_only`
- `a_wrong_passphrase_is_asked_for_again_saying_it_was_rejected`
- `three_wrong_passphrases_are_refused_naming_the_key_and_the_target`
- `an_unanswered_prompt_is_refused_naming_the_key_and_the_fix`
- `a_start_that_fails_fast_is_never_asked_and_is_refused_naming_ssh_add`
- `a_locked_key_on_a_target_with_no_agent_is_never_asked_about`
- `once_loaded_the_check_admits_the_key_from_the_targets_agent`

### tddy-agent-launch — `src/target_start_agent_tests.rs`
- `a_start_by_an_agent_tool_fails_fast`
- `a_start_from_the_form_asks_the_operator`
- `a_start_on_a_daemon_without_an_askpass_endpoint_fails_fast`

### tddy-host-service — `tests/askpass_prompt_rpc.rs` (beside the clone helper's tests)
- `asking_an_operator_raises_their_passphrase_prompt_and_returns_the_decrypted_answer`
- `an_operators_prompt_nobody_answers_expires`

### tddy-session-web — `cypress/component/ResumeAsksForTargetKeyPassphraseAcceptance.cy.tsx`
- `a resume in flight shows the passphrase prompt for the session's host`
- `no prompt is listened for once the resume lands`

**Red verified 2026-12-03 (scoped, macOS):**
- **Acceptance suite:** all 8 fail. Five panic inside #1102's `check_git_key_on_the_target`
  `todo!()` (the behaviour need), and three at `settle_the_git_key_on_the_target`.
- **`start_key_prompting`:** its 3 tests fail at its `todo!()`.
- **`ask_operator`:** its 2 tests fail. The neighbouring clone tests still pass.
   - **Session-web:** both specs fail, because the slot is never mounted. `ResumeKeepsActiveTabAcceptance`
   still passes on the widened double.

**Green verified 2026-12-03 (scoped, macOS):** `target_key_passphrase_acceptance` — 8 passed
(real `ssh-agent`/`ssh-add`, 7.4 s). The host-service and `start_key_prompting` unit tests and the
session-web specs are verified by CI (one scoped target per push, per operator rule).

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **`ssh-add` on the target, with an askpass that reads stdin** (operator's choice). The decrypted key
  never leaves the target; only the passphrase crosses, inside the transport.
- **`exec_streamed`, not `exec`.** A Coder one-shot writes stdin to a temp file on the workspace
  (`coder/one_shot.rs:50-87`), which the PRD forbids for a secret. The streamed path is real pipes
  on both transports.
- **`DISPLAY` plus `SSH_ASKPASS_REQUIRE=force`.** With no tty, `DISPLAY` makes an OpenSSH older than
  8.4 use the askpass too, so the target's OpenSSH version is not probed.
- **The helper relays ssh's prompt text onto its stderr** (measured 2026-12-03, macOS OpenSSH): an
  `ssh-add` given a wrong passphrase through an askpass asks the helper twice and exits 1 with an
  **empty stderr**, so the specified "`Bad passphrase` in the stderr" detection had nothing to read.
  The helper — still secret-free — echoes its argv (ssh's prompt text: `Enter passphrase for …`,
  then `Bad passphrase, try again …`) onto its own stderr, which is the command's stderr the
  streamed exec reads; the rejection is told by the same words the changeset named. OpenSSH builds
  that also print `incorrect passphrase` themselves are matched too.
- **The helper file holds no secret** and is written owner-only. It is left in place: rewriting it
  each time is cheaper than a cleanup that could race a concurrent start.
- **Form vs tool by `orchestrator_session_id`** (operator's choice). This is a policy signal, not a
  security boundary: prompting is a convenience, not a permission.
- **Every resume may ask** (operator's choice to prompt on resume). The only in-process resumers
  resume project-home sessions, which never run on a target. A future headless resumer of a target
  session waits at most `PROMPT_TTL`, then fails with the refusal.
- **Three tries** (operator's choice), as the clone dialog does. The rejection is said in the subject,
  since `HostPromptEvent` has no field for it.
- **No new prompt kind.** The dialog reads "<daemon> is waiting to unlock <key> on <target> and load
  it into its ssh-agent". With the target named in the subject, "its" reads as the target's.

## Responsibility

The operator's answer to #1102's `NotLoaded` refusal:
- asking for the passphrase, from the form and on resume;
- loading the key into the target's own agent;
- failing fast for agent tools.

## Boundaries

- No change to `TargetKeyRefusal`, the key check, the stable link or forwarding. Those are #1102's.
- No form change: that is n2's, and the slot already listens on the parent daemon.
- No change to the Hosts screen's `AddHostKey`, or to `unlock_and_add`.
- No new proto field.

## Placement

**Streak:** `#target-key` — n3 of 3
**Unit:** stack `target-key` — position 3 of 3 (#1102 · n2 · **n3**)
**Base:** `feature/target-key/forward-agent-checkbox` (n2)
**Why stacked:** it acts on #1102's typed refusal and real check (a behaviour need). It sits above n2
only because `gh stack` is a line: n2 and n3 share no edge. The flattening cost is that n3 cannot
merge before n2.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 #1102 | `check_git_key_on_the_target -> Result<TargetGitKey, TargetKeyCheckFailure>` with `Refused(TargetKeyRefusal::NotLoaded { target, git_host, key, agent })`, plus the link pointed at `agent` | `settle_the_git_key_on_the_target` acts on `NotLoaded`, and re-checks after loading | change the check, the refusal variants or their text |
| n1 #1102 | `require_the_git_key_on_the_target`, wired into start and resume | the same two call sites call `settle_…` instead | wire the check a second time, or move it |
| n1 #1102 | `tests/target_login_support` (`a_target_login`, real agent and keys) | this node's acceptance suite | duplicate the fixture |
| n2 | nothing this PR consumes | — | — |

## Draft PR contract

- **Surface:**
  - `AskpassEndpoint::ask_operator` and `Passphrase::from_plaintext`, with `todo!()` bodies;
  - `target_key_passphrase::{OperatorPassphrase, TargetKeyAddFailure, MAX_PASSPHRASE_TRIES, add_key_on_the_target, unlock_with_the_operator}`;
  - `KeyPrompting`, `settle_the_git_key_on_the_target` (in `target_key_passphrase`) and
    `start_key_prompting` (in `target_start_agent`), all `todo!()`;
  - no production surface in `tddy-session-web`: the spec drives the existing pane. Its test double
    `aSessionServiceBackend` now lets `resumeSession` answer later.
- **Failing tests:** every test above.
- `tests/target_login_support/mod.rs` (#1102's fixture) gains only `#![allow(dead_code)]`, because
  a second test binary now uses a subset of it.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no. Its acceptance suite runs #1102's real check (`check_git_key_on_the_target`)
before and after loading the key, so #1102 must be green first. The host-service, `start_key_prompting`
and Cypress tests need only their own surface.
**Concurrent with:** n2.
**Blocks:** nothing.

    n1 ⇒ n2      n1 ⇒ n3      n2, n3: none (flattened into one line)

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-03-target-key-passphrase-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (the shared `#target-key` PRD on #1102)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-03)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-host-service -p tddy-agent-launch`, the session-web spec) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings`, `cargo fmt`, package typecheck)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
