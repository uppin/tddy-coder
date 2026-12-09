# PRD — A pending key passphrase is an inbox item, answerable from any host, with a Desktop notification

**Date:** 2026-12-09
**Type:** Feature
**Streak:** `#key-unlock` 2/7
**Product area:** web, daemon, desktop
**Affected features:** [Session notifications](../../ft/daemon/session-notifications.md),
[Loading a key into a host's ssh-agent](../../ft/web/hosts-screen-add-key.md),
[Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md), Tddy Desktop native notifications

## Summary

Today a host's passphrase question is seen only by a create-session form that is submitting or a
resume pane that is resuming. A question raised while nobody is on one of those screens reaches no
one, and its operation waits out the prompt and fails. The rest of `#key-unlock` raises prompts
mid-session, so they need a surface that is always there.

From this change on, every SSH key passphrase prompt raised for a session also:

- appears as an **inbox item** on that session: the sessions drawer row and the session view, on
  whichever daemon serves the UI, including a peer's prompt that arrives over the common room
- raises a **Desktop OS notification** when the window is not showing that session
- is answered from either place with the same passphrase dialog: host key fingerprint, pinning,
  in-browser encryption

## Proposed changes

- **The prompt names its session and operation.** `HostPromptEvent` gains `session_id` and
  `operation`, filled from n1's `PromptContext`, so the dialog can say "needed by *session* to
  *push*".
- **A session notification per prompt.** The daemon publishes a session notification with a new
  source, `PENDING_PASSPHRASE`, and kind attention-required, when a prompt with a session is issued.
  It publishes a resolving one when the prompt is answered, expires or is cancelled.
  - The notification carries the host and the prompt id, never the key path. The bus filters by OS
    user, but prompts belong to one GitHub user, so the key path is shown only by the dialog. The
    dialog reads it from the GitHub-user-scoped prompt feed.
- **Web.** The drawer row shows an "Unlock key" attention item, and the session view a banner.
  Either opens `HostPassphraseDialog` for that host and prompt. The dialog says the session, the
  operation and the expiry. A notification for a prompt this GitHub user's feed does not carry
  renders as "another operator's key".
- **Desktop.** `desktop_notice_for` treats `PENDING_PASSPHRASE` like a pending question: attention,
  sound, and tapping opens the session.
- **Orchestrators.** They watch session activity, so they see the same "awaiting passphrase"
  notification as the operator. They never see the prompt itself (n3).

## What stays the same

- The create-form and resume-pane dialogs still work as they do.
- Prompt ownership stays with the GitHub user.
- Encryption, pinning and the 120 s and 10 min expiries are n1's.
- There is no app-wide modal; the operator did not choose one.

## Acceptance criteria

- [ ] A prompt issued with a session context carries `session_id` and `operation` on `HostPromptEvent`.
- [ ] Issuing it publishes a `PENDING_PASSPHRASE` attention notification for the session. It names the
      host and the prompt and not the key path. Answering, expiry or cancel publishes the resolution.
- [ ] A prompt raised on a peer daemon reaches the inbox of a UI served by another daemon. It is
      answered on the host that raised it.
- [ ] The drawer row and the session view offer "Unlock key". The dialog opens for that prompt only,
      and the answer reaches the raising host.
- [ ] Tddy Desktop shows a native notification for it, with sound, routed to the session. A focused
      window on that session suppresses it.
- [ ] A prompt with no session context publishes no notification.

## Out of scope

- An app-wide dialog.
- Telegram delivery: the passphrase is never answered there. Telegram may show the line, though
  that is not required.
- Raising new prompts: nodes 4–7.
