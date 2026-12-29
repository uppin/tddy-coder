# Telegram notifier (`telegram_notifier`)

> **Where this code lives.** The module is split at the seam between **transport** and
> **policy**:
>
> | Surface | Crate | Path |
> |---|---|---|
> | `TelegramSender`, `TeloxideSender`, `InlineKeyboardRows`, `send_telegram_via_teloxide`, `send_telegram_with_inline_keyboard`, `send_daemon_lifecycle_message` | `tddy-telegram` | `packages/tddy-telegram/src/sender.rs` |
> | `ActiveElicitationCoordinator`, `TelegramTrackedSessionCoordinator`, the elicitation chat lines, the GitHub-login binding | **`tddy-telegram-control`** | `active_elicitation.rs`, `telegram_tracked_session.rs`, `elicitation.rs`, `telegram_github_link.rs` |
> | `TELEGRAM_INTEGRATION_ID`, `configured_state`, `ReportingSender`, `BotIdentity`, `TeloxideBotIdentity`, `report_bot_identity`, `redact_bot_token` | `tddy-telegram` | `status.rs` — see [Integration status](#integration-status) |
> | **`TelegramSessionWatcher`** and its elicitation caches — everything in *Transition rules* and *Presenter elicitation* below | **`tddy-telegram-control`** | `packages/tddy-telegram-control/src/telegram_notifier.rs` |
> | `telegram_multi_select_shortcuts`, `telegram_bot`, `telegram_session_control`, `telegram_session_subscriber` (`TelegramDaemonHooks`, the operator channel) | **`tddy-telegram-control`** | `packages/tddy-telegram-control/src/` |
>
> The watcher reaches `telegram_session_control`, which drives the daemon's session lifecycle, so it
> lives in [`tddy-telegram-control`](../../tddy-telegram-control/README.md), the crate above both
> this one and `tddy-session-lifecycle`.
>
> **Telegram is a satellite.** Only `tddy-telegram-control` and `tddy-daemon` (the wiring) depend on
> this crate; no session crate and not the kernel does
> (`tddy-daemon-extensions/tests/telegram_is_a_satellite.rs`). The core reaches a chat through the
> kernel's `OperatorChannel` port, which `TelegramDaemonHooks` implements —
> [daemon-kernel.md § Ports](../../tddy-daemon-kernel/docs/daemon-kernel.md#ports). `tddy_telegram_control::telegram_notifier` re-exports the
> `TelegramSender` port and `InlineKeyboardRows` from `tddy-telegram`'s interface; `TeloxideSender`
> and the send functions are named from `tddy_telegram`.
>
> Log targets read `tddy_daemon::…` on purpose: an operator's `log:` filter in `daemon.yaml` is an
> observable interface, so the crate a line comes from does not show in its target.

## Overview

The **`telegram_notifier`** module implements session status notifications using **teloxide** (Telegram Bot API) and the **`log`** crate. It contains pure helpers, an async send path, a **`TelegramSender`** trait for dependency injection, and **`TelegramSessionWatcher`** for transition detection.

## Configuration (`DaemonConfig`)

**`telegram`**: optional **`TelegramConfig`**:

- **`enabled`**: **`bool`** (default false).
- **`bot_token`**: **`String`** — required when the **`telegram`** block is present in YAML (serde deserialization).
- **`chat_ids`**: **`Vec<i64>`** — default empty; each id receives a copy of the message on a qualifying transition.

## Public API

| Item | Role |
|------|------|
| **`session_telegram_label(session_id)`** | Returns **`Some("seg0-seg1")`** when **`session_id`** splits on **`-`** into at least two parts; otherwise **`None`**. Used by the metadata tick, presenter elicitation, the **`/sessions`** list and chain-parent buttons. **Activity alerts do not use it** — those name a session with **`tddy_core::session_label::session_display_label`**, the rule the web drawer applies, so a chat message and a drawer row agree (**[session-notifications.md](../../tddy-session-activity/docs/session-notifications.md)**). |
| **`TelegramSessionWatcher::chats_tracking_session(session_id)`** | **`Option<Vec<i64>>`** — the chats that have Enter-tracked the session, or **`None`** when the tracking map cannot be read. **`Some(vec![])`** ("nobody claimed it", so the caller may broadcast) and **`None`** ("unknown") are deliberately different: treating the second as the first would announce a session one operator had claimed to every configured chat. |
| **`is_terminal_session_status(status)`** | **`true`** for **`completed`** and **`failed`** (ASCII case-insensitive); used for classification and logging. |
| **`mask_bot_token_for_logs(token)`** | Returns a fixed-format string that does not embed the token (length-only metadata). |
| **`send_telegram_via_teloxide(bot, chat_id, text)`** | **`Requester::send_message`**; maps teloxide errors to **`anyhow::Error`**. |
| **`TelegramSender`** | Async trait: **`send_message(chat_id: i64, text: &str)`**, **`send_message_with_inline_keyboard`**, and **`send_html_message(chat_id, html, silent)`** — HTML parse mode, **`disable_notification = silent`**; the caller owns the markup and the 4,096-byte limit. The recording double of `tddy-telegram-control`'s tests keeps the HTML sends (**`RecordedHtmlMessage { chat_id, html, silent }`**) apart from the plain-text record. |
| **`TelegramSessionWatcher`** | Holds **`last_status`**, transition dedupe maps for stream events, **`last_elicitation_signature`** for **`ModeChanged`** dedupe, **`active_elicitation`**: a **`SharedActiveElicitationCoordinator`** shared with **`telegram_session_control`**, and **`telegram_tracked`**: a **`SharedTelegramTrackedSessionCoordinator`** (**`telegram_tracked_session`**) for per-chat **Enter session** binding and workflow-keyboard suppression. **`on_metadata_tick`** implements the baseline / transition / inactive rules; **`on_server_message`** maps **`ServerMessage`** variants including presenter **`ModeChanged`** via **`tddy_telegram_control::elicitation`**. For **`Select`** modes, registers full per-option confirmation strings in **`elicitation_select_options`** (shared with **`telegram_session_control`** for inbound confirmations). **`send_mode_changed_elicitation`** registers each elicitation session per configured chat, sends document/clarification chunks, then either attaches the full inline keyboard for the **primary** token holder (subject to **`TelegramTrackedSessionCoordinator`** policy) or sends a deferred text-only notice when the session is queued. Mutex locks on the coordinator, select-option cache, and tracked-session coordinator use explicit poison handling in production paths (errors are logged; sends degrade rather than panicking on poison). |
| **`ElicitationSelectOptionsCache`** | **`Arc<Mutex<HashMap<session_id, Vec<String>>>>`** — one confirmation string per option index for **`Select`** elicitation. |
| **`SharedActiveElicitationCoordinator`** / **`ActiveElicitationCoordinator`** | **`packages/tddy-telegram-control/src/active_elicitation.rs`**: per-chat **FIFO** of session ids awaiting elicitation; **`active_session_for_chat`**, **`elicitation_callback_permitted`**, **`register_elicitation_surface_request`**, **`advance_after_elicitation_completion`**. Helpers **`should_emit_primary_elicitation_keyboard`** decide whether the full **`eli:s:`** keyboard is attached for a given (**`chat_id`**, **`session_id`**) pair. |
| **`SharedTelegramTrackedSessionCoordinator`** / **`TelegramTrackedSessionCoordinator`** | **`packages/tddy-telegram-control/src/telegram_tracked_session.rs`**: per-chat map Telegram **`chat_id`** → workflow **`session_id`** after **Enter session** or after **`handle_start_workflow`** from that chat; **`should_suppress_workflow_keyboards_for_session`** encodes **no tracking** and **wrong-session** suppression. **`TelegramSessionWatcher::bind_telegram_tracked_session_for_chat`** supports tests and harnesses that assert full keyboards without driving **Enter** in a scenario. |

## Activity alerts on the notification bus

The **`WaitingForInput`** / **`Done`** alert path is not in this module. **`ReportSessionStatus`** — served on **`activity.ActivityService`** by **`tddy-session-activity`** — publishes onto **`SessionNotificationBus`** (**`tddy_session_activity::session_notifications`**). Telegram's operator channel, **`TelegramDaemonHooks`** (**`tddy_telegram_control::telegram_session_subscriber`**), is registered on it through **`OperatorChannelSubscriber`**; it takes attention alerts from the activity-status path, dedupes them per session, and delivers through the daemon's bot sender — see **[session-notifications.md](../../tddy-session-activity/docs/session-notifications.md)**. This module keeps the metadata tick, the presenter **`ServerMessage`** surface, and everything keyboard-bearing.

## Telegram-tracked session gate (`telegram_tracked_session`)

**`TelegramElicitationDispatch`** classifies presenter sends as **`Standard`** or **`QueuePromotionReplay`**. **`Standard`** sends consult **`should_suppress_workflow_keyboards_for_session`**: when suppression applies, **`send_mode_changed_action_lines`** attaches a single **Enter session** row instead of workflow **`callback_data`** prefixes. **`QueuePromotionReplay`** bypasses suppression so FIFO queue promotion still delivers a primary keyboard at promotion time. **`replay_telegram_elicitation_after_tracked_enter`** (with the session-control **`TelegramElicitationReplayBridge`** in integration tests) refreshes presenter elicitation after binding.

## MultiSelect shortcut keyboards (`telegram_multi_select_shortcuts`)

Presenter **`MultiSelect`** clarifications add an inline shortcut row: **Choose none** uses **`eli:mn:<session_id>:<question_index>`**; **Choose recommended** uses a compact **`eli:mr:…`** payload and appears only when **`ClarificationQuestionProto.recommended_other`** is non-empty on the wire event. Each button’s **`callback_data`** stays within Telegram’s **64-byte** limit per key.

**`MultiSelectShortcutElicitationMeta`** (**session id**, **question index**, **`recommended_other`**) lives in **`TelegramSessionWatcher`**, keyed by Telegram chat id and session id, until the operator taps a shortcut or a newer elicitation supersedes it—**Choose recommended** forwards the cached **`recommended_other`** string as clarification **Other** without putting that text in **`callback_data`**.

**`send_mode_changed_elicitation`** applies the same **primary token** / **deferred text** rules as **`Select`**: the per-chat queue head attaches the shortcut row with the full **`MultiSelect`** surface; queued sessions receive the explanatory line without a competing primary keyboard.

Inbound **`telegram_bot`** routes **`eli:mn:`** / **`eli:mr:`** through the same **`authorized_elicitation_surface_gate`** as **`eli:s:`**, **`eli:o:`**, and **`doc:`**. **`handle_elicitation_multi_select_shortcut`** maps taps to **`PresenterIntent::AnswerClarificationMultiSelect`**: **Choose none** → empty indices and empty **Other**; **Choose recommended** → empty indices and the cached **`recommended_other`** as **Other**.

## Elicitation (`tddy_telegram_control::elicitation`)

| Item | Role |
|------|------|
| **`elicitation_signature_for_mode_changed(mc)`** | Canonical string for deduplicating identical **`ModeChanged`** payloads per session. |
| **`telegram_elicitation_line_for_mode_changed(label, mc)`** | **`Some(line)`** for user-gated presenter modes (document review, markdown viewer, feature input, select/multi-select, text input); **`None`** for **`Running`** / **`Done`**. |

*Whether* a mode waits on the operator is not decided here: it is the core's rule,
**`tddy_daemon_kernel::operator_channel::awaits_operator`**, which the drawer indicator uses on every
daemon and the watcher's elicitation queue uses with Telegram. The chat line exists for exactly the
modes that rule names — pinned over every mode by `elicitation.rs`'s
`the_telegram_line_exists_exactly_for_the_modes_that_await_the_operator`. The session list's
`pending_elicitation` flag is read by `tddy-session-activity`'s `pending_elicitation` module.

## Integration status

Telegram reports its state on the daemon's integration status board
([extension-ports.md](../../tddy-daemon-extensions/docs/extension-ports.md#the-integration-status-board-integration_status))
under the id **`TELEGRAM_INTEGRATION_ID`** (`telegram`), label `Telegram`. `tddy_telegram::status`
holds what writes it; `tddy-daemon`'s `runtime` wires it.

| Source | Item | State reported |
|---|---|---|
| the `telegram:` block, read once at wiring | **`configured_state(Option<&TelegramConfig>)`** | no block or `enabled: false` → `Disabled`; enabled with an empty `bot_token` → `Misconfigured { missing: ["bot_token"] }` (the daemon starts no bot for it); otherwise `Connecting` |
| the bot's identity check, before the dispatcher starts | **`report_bot_identity(&dyn BotIdentity, &IntegrationReporter, bot_token)`** over **`TeloxideBotIdentity`** (the Bot API's `getMe`) | `Connected`, or `Unreachable { error }` — also logged at `warn` on `tddy_daemon::telegram` |
| every send the operator channel makes afterwards | **`ReportingSender<S: TelegramSender>`** — `ReportingSender::new(inner, reporter, bot_token)` wraps the `TeloxideSender` the hooks hold | `Connected` on a delivered message, `Unreachable { error }` on a failed one; the caller still receives the failure |

**No error written to the board carries the bot token.** Telegram's API URL embeds it
(`https://api.telegram.org/bot<token>/…`), and an HTTP client's error text quotes that URL.
**`redact_bot_token(text, bot_token)`** replaces every occurrence of the token, written as is and
percent-encoded (`:` as `%3A`), with `<bot-token>`; an empty token redacts nothing. The identity check
and `ReportingSender` pass every error's full chain through it, and `ReportingSender` hands its caller
the redacted error too, since every caller logs what it gets back.

`BotIdentity` (`async fn check_identity(&self) -> anyhow::Result<()>`) is the seam the tests use in
place of a real Bot API.

## Logging

Log target **`tddy_daemon::telegram`** carries **`info`** and **`debug`** lines for send dispatch, tick entry, baseline recording, unchanged status, per-chat sends, and structured **`telegram_traffic`** lines (**`direction`**, **`kind`**, **`chat_id`**, **`session_id`**) for presenter keyboard decisions. Inbound user messages and callback routing summaries use **`tddy_daemon::telegram_bot`**. Inbound message bodies may use **`tddy_daemon::telegram_bot::message-body`** when full text logging is enabled in daemon YAML.

## Dependencies

**`teloxide`** (with **rustls**, default features off where configured in **`Cargo.toml`**) aligns with the workspace **Tokio** stack. **`tddy-daemon-extensions`** supplies the integration status board `status` reports on.

## Tests

- **Unit** (in-module): label extraction, terminal status, masking, inactive session behavior, **`telegram_tracked_session`** coordinator contracts.
- **Integration** (**`tests/telegram_notifier.rs`**): disabled config (zero sends), single send on transition with label in body, no duplicate sends when terminal status repeats.
- **Integration** (**`tests/telegram_tracked_session_acceptance.rs`**): tracked-session gate, **Enter** replay, structured log expectations.
- **Unit** (**`packages/tddy-telegram/tests/telegram_integration_status_acceptance.rs`**): every configured state, send and identity-check outcomes against in-memory senders and identity fakes, and token redaction on both failure paths (as written, percent-encoded, empty token, the caller's error).
- **Unit** (`elicitation.rs`, `mode_gate_tests`): the chat line agrees with `awaits_operator` on every mode.

See **[changesets/](./changesets/)** and **[tddy-daemon's changesets/](../../tddy-daemon/docs/changesets/)** for the wrapped changeset lines.
