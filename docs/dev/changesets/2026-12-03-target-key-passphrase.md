# 2026-12-03 — Target key passphrase: the operator's answer unlocks a target session's key

**Type:** Feature
**Stack:** `#target-key` 3/3 of 3 — [PR #1104](https://github.com/uppin/tddy-coder/pull/1104), node 1 is #1102

A start from the New-session form, or a resume from the sessions pane, on a target whose git key has
a passphrase and is missing from the target's own agent used to be refused outright (#1102). It now
becomes a question for the operator who is looking at the surface:

1. their passphrase prompt is raised for `<key> on <target>` (`AskpassEndpoint::ask_operator` —
   `tddy-host-service`), with the previous rejection said in the subject when one was;
2. `ssh-add <key>` runs on the target with an askpass helper that reads one line from stdin
   (`tddy-agent-launch`'s `target_key_passphrase::add_key_on_the_target`), the passphrase travelling
   only on that command's stdin over the transport's pipes — the decrypted key never leaves the
   target;
3. a wrong passphrase is asked for again, up to three tries; an unanswered prompt or a third
   rejection refuses the start or resume `FAILED_PRECONDITION` naming the key, the target and the
   `ssh-add` fix.

A start by an agent tool (non-empty `orchestrator_session_id`) is never asked — it fails fast with
#1102's refusal, since nobody is at a form to answer. A resume may always ask its caller. A daemon
with no askpass endpoint, or a caller with no GitHub user, fails fast too.

On the web, the sessions pane listens for the session's host's passphrase question while a resume is
in flight (`tddy-session-web`), and the New-session form's existing slot answers it for a start.

Package entries: [`tddy-agent-launch`](../../packages/tddy-agent-launch/docs/changesets/2026-12-03-target-key-passphrase.md), [`tddy-host-service`](../../packages/tddy-host-service/docs/changesets/2026-12-03-target-key-askpass-operator.md), [`tddy-session-web`](../../packages/tddy-session-web/docs/changesets/2026-12-03-target-key-resume-passphrase-slot.md).

Backlog answered: `2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase` —
the operator, deadline and fail-fast questions for target sessions are now answered in that entry;
the daemon-host git callers stay open there.
