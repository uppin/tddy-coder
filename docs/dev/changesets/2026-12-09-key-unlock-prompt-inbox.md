# 2026-12-09 — A session's pending key passphrase is an inbox item its owner answers from any host

**Type:** Feature

`#key-unlock` node 2 (PR #1188). A passphrase question a session's operation raised no longer waits
for somebody to be on the create-session form or the resume pane: every SSH key passphrase prompt
raised for a session appears as an inbox item of that session — the sessions drawer row and the
session view, on whichever daemon serves the UI, a peer's prompt included — and raises a Desktop OS
notification when the window is not on that session. It is answered from either place with the same
passphrase dialog, encrypted for the host that raised it.

- **`tddy-service`** — `host.proto`: `HostPromptEvent.session_id` (9) and `.operation` (10), with
  `enum HostPromptOperation` mirroring `tddy_ssh_key::KeyOperation` value-for-value.
  `activity.proto`: `SESSION_NOTIFICATION_SOURCE_PENDING_PASSPHRASE = 7`,
  `SessionNotificationEvent.passphrase = 14` (`PassphraseNotice`:
  `daemon_instance_id`, `prompt_id`, `operation`, `expires_at_unix_ms`, `resolved`) and its own
  `enum PassphraseOperation` — a local mirror, because importing `host.proto` from `activity.proto`
  breaks the generated host service module. Regenerated in Rust and TypeScript.
- **`tddy-daemon-kernel`** — `SessionNotificationSource::PendingPassphrase`,
  `PassphraseNotice` and `SessionNotification.passphrase`, with the `KeyOperation` re-export; the
  field rolled out to every full-field literal (55 in 7 crates). Gains a `tddy-ssh-key` dependency
  for it.
- **`tddy-host-service`** — `PendingPrompt.context` (mapped from the issue),
  `enum PromptResolution { Answered, Expired, Cancelled }`, and
  `trait PromptLifecycleSink { issued, resolved }` with no-op defaults;
  `InMemoryHostPromptRegistry::with_lifecycle_sink` registers one and tells it about every prompt
  issued (in `register`) and every resolution (from `answer`, and from the expiry reap the next
  registration runs). The registry does no expiry timing. `host_prompt_stream` fills the two new
  wire fields from the prompt's context.
- **`tddy-session-lifecycle`** — `passphrase_notices::PassphraseNoticePublisher`, the
  `PromptLifecycleSink` the daemon registers: a prompt with a session becomes a `PENDING_PASSPHRASE`
  notification, `ATTENTION_REQUIRED`, for the session's OS user, labelled the way the drawer labels;
  its resolution is published as `ACTIVITY` with `resolved`. The notification names the prompt, its
  host and the operation, never the key path. The publisher owns expiry timing — it sleeps to
  `expires_at_unix_ms` and announces the resolution then, so an expiry with no further registry
  activity still publishes; a `resolved` flag dedupes it against the registry's own announcement.
  A prompt of no session publishes nothing.
- **`tddy-session-activity`** — the wire mapping of the new source and notice; the watch matcher
  matches nothing for it (which watch a session waiting on its key wakes is `#key-unlock` 7/7's).
- **`tddy-daemon`** — wires the publisher onto the session-notification bus at the host prompt
  registry (`mount_host/open_shared.rs`).
- **`tddy-telegram-control`, `tddy-host-roster`** — Telegram declines the source (a passphrase is
  answered only where it can be encrypted for the host); the roster's source arm and literals.
- **`tddy-hosts-web`** — `useHostPromptAnswer(instanceId, active, sessionToken, promptId?)` binds
  the hook to one prompt and keeps it when a later prompt lands on the same host's feed;
  `HostPassphraseDialog` says the session, the operation and the expiry when its caller knows them.
- **`tddy-session-web`** — `sessionNotificationRegistry.recordPassphraseNotice` / `pendingPassphrase`,
  wired from `useSessionNotifications`; `PendingPassphraseItem` (`variant="row"` in the drawer row,
  `variant="banner"` in the session view) reads the pending prompt, offers "Unlock key" when the
  operator's own feed carries it, reads "another operator's key" otherwise, opens the dialog bound
  to that prompt id, and surfaces a host refusal instead of flickering to "another operator's".
- **`tddy-desktop`** — `desktop_notice_for` sounds a `PENDING_PASSPHRASE` attention notification and
  routes it to its session; a focused window on the session suppresses it.

Tests: `stream_host_prompts_rpc`'s session/operation case; `passphrase_notices_acceptance` (issue,
answer, expiry, and no-session-publishes-nothing); the Cypress spec
`SessionPendingPassphraseAcceptance.cy.tsx` (drawer row, peer host answered on the peer, session
view banner, another operator's); `native_notifications_unit`'s sound-and-route case plus the
focused-window pin. Deferred with operator consent: the `KeyOperation` → wire-enum mapping is
written out in five places (three Rust, two TypeScript) — a shared conversion is sweep-PR work, as
is splitting `SessionMainPane.tsx` (500 → 510 lines, this PR's banner mount).
