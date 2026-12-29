# Telegram session notifications (daemon)

## Purpose

Operators receive short Telegram messages when a **coding session’s recorded status** moves from one value to another, for sessions that are **active** (tool process alive) and **in progress**.

**Activity alerts** (the `WaitingForInput` / `Done` path) identify a session by the **same label the `tddy-web` session drawer shows it under** — the basename of its `repo_path`, falling back to its `workflow_goal`, falling back to the first eight characters of its id. One rule, `tddy_core::session_label::session_display_label`, serves both surfaces, so a chat message and a drawer row name the same session identically. See [session-notifications-as-indicators](session-notifications.md).

**Every other Telegram surface** — the metadata-tick status line, presenter elicitation, the `/sessions` list, chain-parent buttons — still uses the **short id label**: the first two hyphen-separated segments of the session id (for example `018f1234-5678`). Unifying those is tracked as a follow-up.

## Configuration

Daemon YAML may include an optional top-level **`telegram`** block:

| Key | Type | Meaning |
|-----|------|---------|
| **`enabled`** | boolean | When false or omitted with other keys unset per loader defaults, Telegram sends are not performed. |
| **`bot_token`** | string | Bot API token from BotFather (required when the block is present and used for real sends). |
| **`chat_ids`** | list of integers | Recipients (Telegram chat ids); each qualifying transition results in one message per listed id. |

Unknown keys under **`telegram`** are rejected when the file uses the same **`deny_unknown_fields`** policy as the rest of **`DaemonConfig`**.

### Environment overrides (`.env` / shell)

After the YAML file is loaded, **`tddy-daemon`** merges optional process environment variables (for example values set in a repo-root **`.env`** that **`./web-dev`** loads). This avoids committing secrets in YAML.

| Variable | Meaning |
|----------|---------|
| **`TDDY_TELEGRAM_BOT_TOKEN`** | Bot API token. If there is no `telegram:` block in YAML, a block is created and **`enabled`** defaults to **`true`** unless **`TDDY_TELEGRAM_ENABLED`** is set. |
| **`TDDY_TELEGRAM_CHAT_IDS`** | Comma-separated integer chat ids (e.g. `-1001234567890,123456`). Requires an existing `telegram:` block in YAML **or** **`TDDY_TELEGRAM_BOT_TOKEN`**. |
| **`TDDY_TELEGRAM_ENABLED`** | Explicit **`true`** / **`false`** (also **`1`**/**`0`**, **`yes`**/**`no`**, **`on`**/**`off`**). When unset, a token supplied only via env for a **new** config block enables Telegram; merging a token into YAML does not force **`enabled`** on—set this variable to turn notifications on or off. |

## Message content

Each notification is plain text. It includes:

- A **session label**: the drawer label for activity alerts, otherwise the short id derived from **`session_id`** (first two segments split on **`-`** — for example `018f1234-5678-7abc-8def-123456789abc` → **`018f1234-5678`**). See **Purpose** for which surface uses which.
- A **human-readable transition**: previous status and new status after a change is detected.

## Behavior (library contract)

The **`tddy_telegram_control::telegram_notifier`** module provides:

- **`TelegramSessionWatcher`**: tracks last-seen status per session id. The **first** observation for an active session records a baseline and **does not** send a message. Each **subsequent** change in status triggers at most **one** send per configured chat id.
- **Inactive sessions** (process not alive per caller-provided flag): no sends; internal baseline state for that session is not advanced from these ticks.
- **Unchanged status** on successive ticks (including repeated **terminal** statuses such as **`completed`** or **`failed`**): no additional sends.
- **`send_telegram_via_teloxide`**: performs **`Bot::send_message`** via **teloxide** for production sends; failures surface as **`Result`** errors for the caller to log without panicking.

Secrets: full bot tokens do not belong in log lines; helpers return **masked** representations suitable for diagnostics.

## Integration status

Telegram reports its live state on the daemon's integration status board, shown on the daemon
settings screen beside LiveKit's: **Off** (no block, or switched off), **Missing: bot_token**
(enabled with no token — the daemon starts no bot), **Connecting…**, **Connected** (the bot was
recognised by Telegram, or a message was delivered) or **Unreachable** with the last error (the
identity check or a send failed). A misconfigured or revoked bot is therefore visible to an operator
rather than only in logs. No reported error contains the bot token. See
[Daemon settings § Integration status](daemon-settings.md#integration-status).

## Integration surface

When the daemon spawns a **`tddy-coder --daemon`** session, it connects to the child’s gRPC **`PresenterObserver.ObserveEvents`** stream (see **`tddy-service`** proto) and maps **`ServerMessage`** events to Telegram text (state transitions, workflow completion, goal started, backend selected, and presenter **`ModeChanged`** when the mode requires user input or approval—see **Presenter stream: elicitation** below). Daemon startup and graceful shutdown also send short lifecycle messages when Telegram is enabled.

## Claude Code CLI session activity alerts

When a **claude-cli** session's activity status transitions to **`WaitingForInput`** or **`Done`**,
the daemon sends a Telegram alert. Recipients are resolved with a **tracked-first fallback**:

- If one or more chats are **tracking** that session (bound via the **Enter session** flow or the
  `/start-claude` command), the alert goes **only** to those chats.
- Otherwise — e.g. a session started from the **web UI** or `claude` directly, which no chat is
  tracking — the daemon falls back to the configured **`telegram.chat_ids`** broadcast list (the same
  recipients used for lifecycle and metadata-tick notifications).
- If no chat tracks the session **and** `telegram.chat_ids` is empty, there is nobody to notify and
  no message is sent.

### Trigger conditions

| New status | Meaning | Message sent? |
|------------|---------|---------------|
| **`WaitingForInput`** | The agent hit a permission prompt, an elicitation dialog or a question, or is idle waiting for the next user prompt | ✓ |
| **`Done`** | The agent finished responding for this turn | ✓ |
| `Started` / `Running` / `ExecutingTool` / `Ended` | Startup, agentic loop, tool execution, session end | — |

Repeated delivery of the **same status** (e.g. `WaitingForInput` sent again without a status
change in between) does **not** send a second message. Only a genuine transition triggers a send.

### Message copy

- **`WaitingForInput`**: `"🔔 Session <label>: <product> needs your input (permission, question, or your next prompt). Attach via the web UI or \`tddy-tools pty-relay\`."`
- **`Done`**: `"✅ Session <label>: <product> finished this turn. Attach to continue."`

`<label>` is the session's **drawer label** — the basename of its `repo_path`, else its `workflow_goal`, else the first eight characters of its id (`tddy_core::session_label::session_display_label`). A session working in `/home/dev/my-feature-branch` reads as `Session my-feature-branch`. `<product>` is the session agent's product name from its spec (`Claude Code`, `Muse Code`, …).

### What the session is asking

A permission prompt or a question call (`AskUserQuestion`, `request_user_input`) is alerted with its content instead of the
generic `WaitingForInput` line ([claude-cli-session.md § What a session is asking](claude-cli-session.md#what-a-session-is-asking)).
Sent loud, in Telegram's HTML mode, once per `request_id`; the session's own words have `&`, `<` and
`>` escaped:

- **Permission:** `<i>Session {label} wants to run</i> <code>{tool}</code>: <code>{summary}</code>`
  (no `: …` when the summary is empty).
- **Question:** `<i>Session {label} asks</i>`, then for each question its header in bold (when it has
  one), its text (with ` (choose several)` when multi-select) and one `• label: description` line per
  option (`• label` with no description), blocks separated by a blank line.

A question set longer than Telegram's 4,096-byte limit is split into several messages, each
well-formed HTML on its own, with the splitter agent-written notifications use. A chat that refuses
one is sent none of the rest. No "needs your input" line follows for the same prompt.

**Held for a grace period first.** A harness reports a permission request before its own policy
settles it — Muse's report-only hooks never carry Muse Code's Auto-review or allow-list
decision, a Claude Code prompt may be answered by its orchestrator, and any prompt may be
answered quickly at the terminal — so the alert is held for
`PENDING_QUESTION_ALERT_GRACE_PERIOD` (15 seconds) before it is sent. If the session settles the
question in that time (its tool runs, a new turn starts, the turn finishes, the session ends or
becomes active), the held alert is dropped and no message is sent: the prompt was never waiting
on a person. Still pending when the period ends, it is sent exactly once per request, as above.
No hook payload carries a "settled by the harness" signal; the session moving on is the signal,
and the grace period is what lets it arrive first.

### Routing

Routing prefers the **tracked session** binding — the same `SharedTelegramTrackedSessionCoordinator`
used for workflow keyboard suppression. When a chat has the session marked as tracked (via
`/start-claude` completion or **Enter session**), only those chats receive the alert. When **no** chat
tracks the session, routing falls back to the configured **`telegram.chat_ids`** broadcast list so
sessions started outside Telegram (web UI / direct `claude`) still notify operators.

### Source of the `WaitingForInput` signal

The status arrives via the **`ReportSessionStatus`** gRPC RPC on **`activity.ActivityService`**,
which the per-worktree `tddy-tools session-hook` calls whenever Claude Code fires a `Notification`
hook event with `notification_type` of `permission_prompt`, `elicitation_dialog`, or
`idle_prompt`. See
[claude-cli-session.md § Activity status](claude-cli-session.md#session-activity-status-via-per-worktree-hooks).
No PTY/ANSI scraping is involved.

### Implementation surface

Telegram reaches the daemon's core as its **operator channel**: one port
(`tddy_daemon_kernel::operator_channel::OperatorChannel`) through which a session's presenter events
(elicitations, state lines) and its attention-worthy notifications reach a chat. Telegram's
implementation is **`TelegramDaemonHooks`** (`tddy_telegram_control::telegram_session_subscriber`);
the daemon installs it on the session host and registers it on the **session-notification bus**,
which **`tddy_session_activity`'s `report_session_status`** publishes to after
`update_activity_status_on` succeeds. A daemon without Telegram installs the port's null object, and
nothing else changes for it: the drawer indicator still lights on every daemon, because the rule for
"this presenter mode waits on a human" is the core's, not Telegram's.

From the bus, the channel takes only `AttentionRequired` notifications from the activity-status path
and from agents (declining `Activity`, so no new Telegram traffic, and declining presenter-sourced
events, which reach the channel directly with their keyboard-bearing surface below — so nothing is
sent twice). It holds a per-session record of the last status line delivered so an unchanged status
reaches a chat once — an agent-written notification is never de-duplicated — and
resolves recipients tracked-first: `chats_tracking_session(session_id)` on the
shared tracked coordinator when it reports chats, otherwise the enabled `telegram.chat_ids`
broadcast list. When that lookup cannot be read at all it sends **nothing** rather than falling back
to the broadcast, so an unreadable tracking map cannot turn a targeted alert into an announcement.

The bus and its other subscriber — the `StreamSessionNotifications` feed that drives the web's
per-session indicators — are described in
**[session-notifications-as-indicators](session-notifications.md)**.

## Agent-written notifications

An agent that runs `tddy-tools notify` (see
[session-notifications § Agent-written notifications](session-notifications.md#agent-written-notifications))
reaches the same recipients as an activity alert — tracked chats first, else `telegram.chat_ids` —
in **HTML parse mode**, laid out as:

```
<b>title</b>
<i>session label</i>

body, rendered from markdown

#/sessions/<id>?host=<daemon instance>
```

- **Markdown rendering.** Bold, italic, inline code, code blocks and links render (`b`, `i`, `code`,
  `pre`, `a`); headings render bold; lists flatten to `•` lines; every other construct — raw HTML in
  the body included — is escaped text, because the Bot API rejects a whole message over one unknown
  tag or one unescaped `<`. The title and the label are escaped as text. An empty body leaves no
  empty section.
- **Chunking.** A message over Telegram's 4,096-byte limit is split into several, breaking at
  whitespace and never inside a tag, an entity or a character. Each message is well-formed on its
  own: one that ends inside a tag closes it, and the next reopens it.
- **Sound.** Without `--sound` every message is sent with `disable_notification`, silently.
- **Delivery.** Each chat gets every message in order; a chat that refuses one is sent none of the
  rest of that notification (the tail of a body without its head is worse than none) while the other
  chats still get theirs. Two identical agent notifications are both delivered.

## Presenter stream: elicitation (`ModeChanged`)

With Telegram enabled, **`TelegramSessionWatcher::on_server_message`** classifies **`ServerMessage`** **`ModeChanged`** payloads from **`PresenterObserver.ObserveEvents`**. Modes that require a human gate—document review, markdown viewer, feature input, clarification (**`Select`** / **`MultiSelect`**), and free-text **`TextInput`**—produce Telegram traffic per qualifying event. Autonomous modes **`Running`** and **`Done`** do not produce elicitation Telegram lines. Identical **`ModeChanged`** signatures per session id dedupe repeat sends so stream replays do not flood configured chats. Which modes qualify is the core's rule (**`awaits_operator`**), the same one that turns a session's drawer dot yellow, so Telegram and the drawer never disagree about a gate. Module **`tddy_telegram_control::elicitation`** holds the dedupe key material and line templates; **[telegram-notifier.md](../../../packages/tddy-telegram/docs/telegram-notifier.md)** records the public hooks.

### Document review and markdown viewer

When the presenter asks the operator to **review / approve / reject** a document (document-review or markdown-viewer modes), Telegram must deliver:

1. **The full text of the document under review**, sent as one or more Telegram messages as needed (respect message size limits; reuse the same chunking approach as plan text in **`chunk_telegram_text`** where applicable).
2. **A follow-up message** carrying an inline keyboard with **Approve**, **Reject**, and **Refine** (labels must match the Virtual TUI / web semantics; if the product uses **View** / **Back** in some modes, those remain additional or alternate rows as defined by the presenter).

Formatting: adapt session markdown to what Telegram can render. The Bot API accepts **`parse_mode`** (e.g. MarkdownV2, HTML) or explicit **`entities`**; offsets and lengths for custom entities follow Telegram’s rules: lengths are measured in **UTF-16 code units** (not UTF-8 bytes or Unicode scalar counts), with supplementary-plane code points counting as two units. See **[Styled text with message entities](https://core.telegram.org/api/entities)** on [core.telegram.org](https://core.telegram.org/api/entities). Implementations should validate entity spans after conversion and split oversized content across messages when required.

**Security:** Do not paste unrelated secrets into chat; the requirement is to transmit the **review artifact** (plan/PRD text the workflow is asking the human to approve), not arbitrary environment or credential dumps.

### Clarification select (`Select`)

For **`Select`** clarification, the notification includes the usual short action line plus a **multi-line listing**: one line per option (full label; optional description on the same line). Inline keyboard buttons use **numeric labels** (1, 2, …) so the full text lives in the message body. After the operator chooses, the inbound Telegram path sends a **confirmation** message that repeats the **full** selected option text (label; description on a following line when present). The daemon keeps the per-option strings in a small in-memory cache keyed by session id so the confirmation matches the presenter without stuffing long text into **`callback_data`** (64-byte limit).

### Clarification multi-select (`MultiSelect`)

Outbound **`MultiSelect`** notifications append a shortcut row (**Choose none**, **Choose recommended** when **`recommended_other`** is non-empty on the wire proto) beside the usual short hint. **`callback_data`** uses **`eli:mn:<session_id>:<question_index>`** and **`eli:mr:…`** with a **≤64-byte** budget per button. **`TelegramSessionWatcher`** holds **`MultiSelectShortcutElicitationMeta`** (**session id**, **question index**, **`recommended_other`**) keyed by Telegram chat id plus session id until the shortcuts are tapped or superseded — the same **`recommended_other`** string is forwarded as clarification **Other** on **Choose recommended**. When the chat queue designates another session as primary, shortcut taps for a non-head session remain blocked at the inbound gate (**[telegram-session-control.md](telegram-session-control.md)**).

### Concurrent sessions in one chat (elicitation queue)

- **`ActiveElicitationCoordinator`:** A process-wide structure (shared with inbound **`telegram_session_control`**) records, per Telegram chat id, an ordered list of sessions that need elicitation surface. The list front is the session that may receive the **primary** inline keyboard for **`ModeChanged`** elicitation — **`Select`** (**`eli:s:`** / **`eli:o:`**), **`MultiSelect`** (**`eli:mn:`** / **`eli:mr:`** when present), document review (**`doc:`**), etc.
- **Registration:** Each outbound **`ModeChanged`** that represents user-facing elicitation registers the session for every configured **`chat_ids`** entry. Duplicate ids in the queue for the same chat are ignored.
- **Deferred surface:** When a session is registered but is **not** at the head of its chat queue, the notifier sends the action line as **text** (with a short “queued” explanation) and **does not** attach the full primary inline keyboard for that session (including **`Select`** numeric rows, **`MultiSelect`** **`eli:mn:`** / **`eli:mr:`** shortcuts, **`doc:`** review rows — whichever applies), so only the head session attaches a competing primary **`ModeChanged`** keyboard in the chat.
- **Depth monitoring:** When the per-chat queue length exceeds an internal threshold, the daemon emits a **warning** log line for operators (see **[telegram-notifier.md](../../../packages/tddy-telegram/docs/telegram-notifier.md)** and **`active_elicitation`**).

### Telegram-tracked session (keyboard gate)

Each configured Telegram **`chat_id`** holds an optional **tracked** workflow **`session_id`**: the session the operator chose to drive from Telegram for **workflow action** inline keyboards (elicitation **`eli:*`**, document review **`doc:*`**, plan / markdown approval rows, and related presenter **`ModeChanged`** surfaces).

- **Binding:** Established when the operator completes **Enter session** for that workflow session (same **`enter:<session_id>`** callback schema as the session list; see **[telegram-session-control.md](telegram-session-control.md)**).
- **Suppression:** When the chat has **no** tracked session, or the tracked session id **differs** from the outbound elicitation target, **`TelegramSessionWatcher`** sends the presenter action line with a single **Enter session** keyboard row instead of the full workflow keyboard. Plain text portions (document body, option listing in the message body) still follow the usual chunking rules; only **workflow action** inline keyboards are withheld under this policy.
- **Primary queue token unchanged:** The **active elicitation token** / FIFO rules in **`ActiveElicitationCoordinator`** still decide whether a session is **primary** for a chat; the tracked-session gate applies in addition when the session **is** primary and would otherwise attach a workflow keyboard.
- **Queue promotion replay:** Presenter **`ModeChanged`** sends classified as **queue promotion replay** bypass the tracked-session gate so promoted sessions attach their primary keyboards without requiring a second **Enter** after queue advancement.
- **Replay after Enter:** After binding, the daemon **re-sends** the pending presenter elicitation surface for that session (dedupe signatures align with intentional replay so the operator receives the full keyboard).
- **Clearing:** The association drops when the workflow reaches **WorkflowComplete** for that tracked pair, when **session delete** removes the tracked session, or when an explicit per-chat clear runs (leave / future control-plane hooks).
- **Traffic logs:** Structured lines on **`tddy_daemon::telegram`** describe outbound keyboard classes (**`workflow_keyboard`**, **`enter_only_keyboard`**, **`mode_changed`** routing) with **`chat_id`** and **`session_id`**. Inbound user text and callback routing use **`tddy_daemon::telegram_bot`** (and related helpers); **`callback_data`** appears only as a **short prefix** in logs—payloads remain compact opaque tokens. Full bot tokens never appear in logs (**`mask_bot_token_for_logs`** and related helpers).

### Other elicitation modes

For modes that are **not** full-document review (feature input, free-text **`TextInput`**), messages remain short hints: short session label and explicit **approval** or **input** wording. **`Select`** adds the numbered listing above; primary-queue **`MultiSelect`** adds the shortcut row described in **Clarification multi-select**; deferred-queue sessions omit competing primary keyboards while still emitting the queued explanatory text line.

Callers that read **`.session.yaml`** (or equivalent) on an interval can still use **`TelegramSessionWatcher::on_metadata_tick`** with **`session_id`**, **`status`**, **`is_active`**, **`DaemonConfig`**, and **`TelegramSender`**. Technical detail lives in **[telegram-notifier.md](../../../packages/tddy-telegram/docs/telegram-notifier.md)**.

## Tests

Automated coverage includes unit tests for labels, terminal-status classification, token masking, the integration states and token redaction, the operator channel's interest filter and one-send-per-alert dedupe, **telegram-tracked session** coordinator contracts, and integration tests with a mock sender (no live Telegram network in CI), including **`telegram_tracked_session_acceptance`** for gate, **Enter** replay, and log-shape assertions alongside existing concurrent-elicitation and multi-select suites.

## Telegram session control (library harness)

The **`tddy_telegram_control::telegram_session_control`** module implements parsing, chunking, **`changeset.yaml`** routing writes, presenter input bytes, and the **`TelegramSessionControlHarness`** that the daemon's **`telegram_bot`** dispatcher drives and the integration tests drive directly. **`InMemoryTelegramSender`** stores optional inline keyboard labels for those tests. Product reference: **[telegram-session-control.md](telegram-session-control.md)**.

## Related documentation

- **[telegram-notifier.md](../../../packages/tddy-telegram/docs/telegram-notifier.md)** — implementation reference. The transport half lives in `tddy-telegram`; `TelegramSessionWatcher` and the rest of the control plane in [`tddy-telegram-control`](../../../packages/tddy-telegram-control/README.md).
- **[ConnectionService](../../../packages/tddy-daemon/docs/connection-service.md)** — session listing and metadata sources used elsewhere in the daemon.
- **[systemd-install.md](systemd-install.md)** — where **`daemon.yaml`** is installed in production.
