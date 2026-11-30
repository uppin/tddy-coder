# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

On a target whose git asks for a credential nobody answers — Coder's `gitaskpass` for an account
that is not linked, printing *"Open the following URL to authenticate with Git: <url>"* and then
blocking — a clone or fetch waited until the 600 s start deadline cut it, with nothing on the
stream or the record saying why.

- `tddy-remote-shell`: `classify_auth_prompt` recognises the four credential prompts a clone or
  fetch prints (`CoderExternalAuth` with its url, `GitCredentialPrompt`, `GithubSamlSso` with the
  page it names, `SshPublickeyDenied`), and `AuthWatch` — an `ExecObserver` every transport wraps
  its runner in when an `ExecRequest` is marked `fail_on_auth_prompt()` — stops the command on the
  target at the first prompt and fails the call `RemoteShellError::NeedsAuthentication { address,
  kind, url }`, well inside two seconds instead of at the deadline. `RemoteCallOutcome` gained
  `NeedsAuthentication`. A slow clone printing progress is never cut off: only the four prompt
  shapes match.
- `tddy-git`: remote clones and fetches mark the request `fail_on_auth_prompt()`;
  `GIT_ASKPASS` is never cleared — that would break Coder external auth for a linked account and
  lose the url.
- `tddy-service`: `StartSessionEvent.needs_authentication` (field 10,
  `StartNeedsAuthentication { host, kind, url, advice }`) and
  `StartRemoteCall.Outcome.OUTCOME_NEEDS_AUTHENTICATION`.
- `tddy-agent-launch`: a cut whose clone stopped on a prompt fails `FAILED_PRECONDITION`
  (`remote_checkout_failed`) naming host, url and advice, after telling the stream
  `needs_authentication` first; every other failure stays `INTERNAL`.
- `tddy-session-files`: `AttachmentProgressSink::needs_authentication` sends the event.
- `tddy-tool-engine`: the start ledger folds the event into its record (`error_kind =
  "needs_authentication"` plus the prompt), and the `StartAttention` hook tells the operator once
  when a start ends that way.
- `tddy-daemon-rpc`: the hook publishes one `warning` operator notification through the home
  session's `NotifyOperator` port (PR [#1083](https://github.com/uppin/tddy-coder/pull/1083), node
  B of the remote-clone credential-hang stack; PR
  [#1082](https://github.com/uppin/tddy-coder/pull/1082) made the hang visible and cleans it up).

Deferred: the oversized-file records this PR grew —
`packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md` (576 → 601),
`packages/tddy-remote-shell/docs/code-issues/oversized-file-coder.md` (524 → 544) and
`packages/tddy-tool-engine/docs/code-issues/oversized-file-start-ledger.md` (531, first
detection) — all deferred to a follow-up branch after the stack lands, each file also being
touched by the stack's parent. A legitimately slow clone still meets the 600 s start deadline
(`docs/dev/todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`).
