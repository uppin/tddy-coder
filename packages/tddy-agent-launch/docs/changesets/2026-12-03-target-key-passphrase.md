# 2026-12-03 — Target key passphrase: the operator's answer loads the key into the target's agent

**Type:** Feature

`target_key_passphrase.rs` turns #1102's `TargetKeyRefusal::NotLoaded` into a question for the
operator looking at the form, the only place they could answer it without logging into the target:

- `add_key_on_the_target(shell, key, agent, passphrase)` loads the key into the target's own
  ssh-agent: the owner-only askpass helper `~/.ssh/tddy-askpass-stdin` (reads one line from stdin,
  relays ssh's prompt text onto its stderr — no secret in it), then `ssh-add` through
  `RemoteShell::exec_streamed` with `SSH_AUTH_SOCK`/`SSH_ASKPASS`/`SSH_ASKPASS_REQUIRE=force`/`DISPLAY`
  set. The passphrase travels only on that command's stdin — never argv, environment or a file — so
  the streamed exec, not Coder's one-shot stdin file, is the path. A rejection (`Bad passphrase`,
  relayed or printed) is `TargetKeyAddFailure::WrongPassphrase`; anything else `Failed(stderr tail)`.
- `unlock_with_the_operator(shell, refusal, operator, asker)` answers a `NotLoaded` refusal by asking
  through `OperatorPassphrase` (implemented by `AskpassEndpoint::ask_operator`) with the subject
  `<key> on <target>` — after a rejection, `(the previous passphrase did not unlock it)` — up to
  `MAX_PASSPHRASE_TRIES` (3). An unanswered prompt, a third rejection and every other refusal are
  `FAILED_PRECONDITION` naming the key, the target and the `ssh-add` fix.
- `settle_the_git_key_on_the_target(shell, git_url, prompting)` (`KeyPrompting::{FailFast,
  AskOperator}`) checks the key, answers a `NotLoaded` with the operator when prompting allows, and
  checks again. `target_start_agent::start_key_prompting` chooses it: `FailFast` for a start an agent
  tool made (non-empty `orchestrator_session_id`) or when the daemon has no askpass endpoint or the
  caller has no GitHub user; `AskOperator` otherwise. `start_cli_harness` settles with it where it
  checked; `resume_cli_harness` settles through `settle_the_resumed_git_key_on_the_target`, always
  asking its caller when the daemon can raise the prompt. The test-only wrapper
  `require_the_git_key_on_the_target` is gone — its forwarding skip lives in `settle_…` now, and its
  unit test drives `settle_the_git_key_on_the_target`.

Acceptance (`tests/target_key_passphrase_acceptance.rs`, real `ssh-keygen`/`ssh-agent`/`ssh-add` over
`target_login_support`'s throwaway login): the key is loaded with the operator's passphrase; the
passphrase reaches the target on stdin only (no command line, no file under the login holds it); a
wrong passphrase is asked for again saying it was rejected; three wrong ones are refused naming the
key and the target; an unanswered prompt is refused naming the fix; an agent tool's start is never
asked; a locked key with no agent on the target is never asked about; once loaded the check admits
the key from the target's agent.

Deferred: the `opencode_cli_spawn/resume.rs` split (541 → 553 production lines) —
`oversized-file-opencode-cli-spawn-resume.md`, after the `#target-key` stack lands.
