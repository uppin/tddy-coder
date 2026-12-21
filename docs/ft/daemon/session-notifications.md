# Session notifications — one bus, several surfaces

**Status:** Shipped
**Updated:** 2026-10-26

## Overview

When something happens in a coding session that an operator should know about — the agent needs an
answer, it finished a turn, it is working — the daemon publishes a **session notification**.
Subscribers declare which kinds they want. The daemon's **operator channel** — the chat an operator
is reached on, which is **Telegram** when one is configured — is one; **`tddy-web`'s drawer
indicators** are another. The operator channel is also where a workflow session's elicitations are
delivered, with their keyboards, so both of a session's ways of reaching its operator end at one
place.

Telegram used to *be* the notification system rather than a surface on top of one, and it named
sessions by their uuid prefix while the web named them by worktree — so a chat message could not be
matched to a row in the drawer.

## One label, everywhere

An **activity alert** names a session the way the web session drawer names it: the **name it was
given** (`display_name` — by the web's rename, at its start, by an orchestrator's `RenameSession` or
by its own agent's `tddy-tools rename-session`; see
[Session names](../web/session-drawer.md#session-names)), falling back to the basename of its
`repo_path`, falling back to its `workflow_goal`, falling back to the first eight characters of its
id. A session named "Fix the login flow" reads as `Session Fix the login flow`, and an unnamed one
working in `/home/dev/my-feature-branch` as `Session my-feature-branch`, in a chat *and* on its
drawer row. The rule is `tddy_changeset::session_label::session_display_label`, mirrored by the
web's `sessionDrawerLabel`; the daemon reads the name first, so a named session costs no worktree or
goal lookup.

The other Telegram surfaces — the metadata-tick status line, presenter elicitation, the `/sessions`
list, chain-parent buttons — still use the short-id label, and so do not show a session's name yet.
Unifying those is a tracked follow-up.

## What is notified

| Kind | Raised by | Telegram | Drawer dot |
|---|---|---|---|
| `ATTENTION_REQUIRED` | `WaitingForInput`, `Done` | ✓ (unchanged copy) | yellow |
| `ATTENTION_REQUIRED` | a claude-cli permission prompt or `AskUserQuestion` (source `PENDING_QUESTION`, carrying `question`) | ✓ *(names the tool, or lists the options)* | yellow |
| `ATTENTION_REQUIRED` | a presenter elicitation | ✓ *(via its own keyboard surface)* | yellow |
| `ATTENTION_REQUIRED` | the agent itself, with `tddy-tools notify` or the `NotifyOperator` exec tool (source `AGENT`) | ✓ *(rendered markdown, see below)* | yellow |
| `ATTENTION_REQUIRED` | a session's SSH key passphrase prompt (source `PENDING_PASSPHRASE`, carrying `passphrase`); its resolution is published as `ACTIVITY` | — | an "Unlock key" item on the row and in the session view |
| `ACTIVITY` | `Started` / `Running` / `ExecutingTool`, an agent tool call, a workflow state change | — | blinking green |
| `ATTENTION_REQUIRED` | the session's agent ending (source `SESSION_ENDED`, carrying `ended { outcome, exit_code }`; text `⏹ Session {label} ended: {outcome}`) | — | — *(an ended session already reads as stopped)* |
| `ATTENTION_REQUIRED` | a stopped agent captured before its SIGKILL (source `AGENT_CAPTURED`, carrying `captured { trigger, path, pid }`; text `📸 Session {label}: agent {pid} outlived its stop grace; captured to {path}`) | ✓ | — *(no session-watch kind matches it)* |

The end announcement names **what ended it** (`cause`): the agent itself (`exited`), a stop, delete
or close someone asked for (`stopped`), or the daemon's own shutdown (`shutdown`) — the last is not
the run's end, and the session's [agent-run record](session-liveness.md#the-agent-run-record) leaves
it `running` for the next daemon to reactivate. The notification itself is unchanged.

**One notification per question.** A report that records a question publishes one
`PENDING_QUESTION` notification and no separate status one; its drawer text is
`🔔 Session {label} wants to run {tool}: {summary}` or `🔔 Session {label} asks: {first question}`.
The `WaitingForInput` status that follows the same prompt carries the same `question`, and Telegram
declines it, so the operator is told once.

**A session's pending key passphrase.** When an operation serving a session needs a locked SSH
key's passphrase — the start clone first ([Cloning over SSH](clone-ssh-passphrase.md)) — the daemon
publishes a `PENDING_PASSPHRASE` notification, `ATTENTION_REQUIRED` while the prompt waits and
`ACTIVITY` once it is answered, expires or is cancelled. It carries a `PassphraseNotice`: the host
that raised the prompt (the one the answer goes to, a peer daemon included), the prompt id, the
operation and the expiry — and **never the key path**, because the bus is scoped to the OS user
while a prompt belongs to one GitHub user; the dialog reads the key from the operator's own prompt
feed ([Add a key](../web/hosts-screen-add-key.md)).

- **A start's prompt belongs to its orchestrator.** A start's own session does not exist while it
  waits, so a start an agent tool made raises its prompt for the **orchestrating session** — the
  item lands on that session's row and its Desktop notification. A form start's prompt belongs to no
  session and publishes nothing; the form itself shows the dialog.
- **A withdrawn prompt resolves cancelled.** When a start stops waiting — cancelled, or out of time —
  its prompt is withdrawn and the item turns `ACTIVITY` with the cancelled resolution.
- **Where it shows.** The sessions drawer row and the session view render an "Unlock key" item that
  opens the passphrase dialog bound to **that** prompt id — a later prompt on the same host never
  replaces the one the item was raised for. A notification whose prompt that feed does not carry
  reads as another operator's key and offers no dialog. A vault prompt's item reads "Unlock vault"
  and names the daemon whose vault is locked; it answers through the store the same way.
- **The Desktop shows it.** Tddy Desktop turns it into a native notification with sound, routed to
  the session, suppressed by a focused window on it
  ([Native notifications](../desktop/tddy-desktop-tauri.md#native-notifications)).
- **The inbox item answers through the store.** Every prompt — this daemon's or a peer's —
  is answered through the serving daemon's prompt store: plaintext over the local link, a peer's
  answer encrypted by the serving daemon under that peer's pinned key. The dialog closes when the
  feed reports the prompt's resolution. A dismissal declines the prompt and stops the wait
  at once.
- **Telegram declines it.** A passphrase is answered only where it can be encrypted for the host it
  was raised on — or handed over the local link through the serving daemon's store — the inbox and
  the Desktop, never a chat.
- **Orchestrators see the notification, not the prompt.** The project log keeps the record, but no
  session watch matches the source yet; which watch a session waiting on its key wakes is decided
  where an orchestrator first has to see it (`#key-unlock` 7/7).
- **Expiry is published on its own.** The registry notices an expiry only when its map is next
  touched, so the publisher that raises the notification sleeps to the prompt's expiry and announces
  the resolution then. A prompt of no session — the add-key, a desktop's credentials — publishes
  nothing.

**Telegram traffic did not grow.** `ACTIVITY` exists for indicators; sending it to a chat would turn
every tool call into a message.

**Messages between sessions are not operator notifications.** A `PostSessionMessage` record (source
`message`, `#activity-wake` 5/5) is published `ATTENTION_REQUIRED` so the project log, the waker and
the long polls take it unchanged, but every human-facing surface skips the source: Telegram's
channel declines it, the drawer's stream never carries it, Tddy Desktop's native notifications drop
it, and the project log keeps it out of `ReadProjectNotifications` / `WaitProjectNotifications`.
It is its recipient's, read through the inbox watch and `ReadSessionMessages`
([Project concept § Messages between sessions](project-concept.md#messages-between-sessions)).

**Trunk commits are not operator notifications either.** A new commit on a project's remote trunk
(source `trunk_commit`, `#orchestra` 5/9) is published as `ACTIVITY` on each subscribed
orchestrator's own session. The project log keeps it, though it is activity, and the waker takes it,
so an orchestrator's self-watch fires and an idle one is woken; Telegram, the drawer's stream and
Tddy Desktop skip it, and `ReadProjectNotifications` / `WaitProjectNotifications` never list it
([Project concept § Watching the trunk](project-concept.md#watching-the-trunk)).

**Work-queue moves are their queue owner's.** Moving a work item — a reorder in the queue view, or an
agent changing its parents with `work_item_set_parents` (source `work_queue`, `#workqueue` 8/14) — is
published on the session that owns the queue, its text one line naming the item, the change and who
made it (`Work item {title} ({id}) moved from position 2 to 1, by octocat`). A move by the operator or
by another session's agent is `ATTENTION_REQUIRED`, so the owner's `work_queue` self-watch fires and an
idle owner is woken; a move the owner's own agent made is `ACTIVITY` — kept in the project log, never
delivered to it. Like trunk commits, Telegram, the drawer's stream, Tddy Desktop and
`ReadProjectNotifications` / `WaitProjectNotifications` skip it
([Project concept § Watching sessions](project-concept.md#watching-sessions)). Adding, deleting,
annotating or linking an item publishes nothing.

## Agent-written notifications

Every other notification is a fixed sentence the daemon writes. An agent in a daemon-launched
session whose agent declares `operator_notify` (claude, cursor) can instead tell its operator, in its own words, what finished or
what is blocked:

```bash
tddy-tools notify "Parallel run finished" --body "4 done, **1 blocked**" --level success --sound
```

- **Arguments.** A one-line title; an optional markdown `--body` (`--body -` reads it from stdin); a
  `--level` of `info` (default), `success`, `warning` or `error`; `--sound` to alert audibly.
- **Limits are refusals, never truncation.** The title must be 1–200 characters after trimming and
  the body at most 2,000. A message over a limit is refused with a reason naming the part that was
  too long, so the agent learns it and can say it again, shorter.
- **Not fail-quiet.** Unlike the hooks, the command prints `Notification sent` on success and exits
  non-zero with the reason when the environment is missing, the daemon cannot be reached, or the
  daemon refuses.
- **Credentials come from the session pointer.** The launch writes `TDDY_SESSION_ID`,
  `TDDY_OS_USER`, `TDDY_HOOK_TOKEN` and exactly one of `TDDY_DAEMON_SOCKET` (the session OS user's
  agent-tool socket, which a daemon-launched agent is always given) or `TDDY_DAEMON_URL` into the `notify` map of the owner-only
  `<session_dir>/session.json` under `<tddy_home>`, at start and again at resume; the agent process is given none of
  them as variables, and the command adopts them through the per-session `bin/tddy-tools` wrapper
  on its `PATH` (or an explicit `--session-file`).
  These are the credentials the session's hooks already hold, so they
  grant nothing new — see
  [Claude Code CLI session § Notifying the operator](claude-cli-session.md#notifying-the-operator).
- **Authenticated like a hook.** `ActivityService.ReportOperatorNotification` refuses a session that
  does not run an agent declaring `operator_notify` (`FAILED_PRECONDITION`), then a session that recorded no hook token
  or a token that does not match it (`PERMISSION_DENIED`).
- **What is published.** One `ATTENTION_REQUIRED` notification with source `AGENT`. Its `text` is the
  title, so a surface that knows nothing of agent notifications still shows one line; beside it the
  notification carries the title, the markdown body, the level, the sound flag and the session's web
  route `#/sessions/<id>?host=<daemon instance>`.
- **Never de-duplicated.** Two identical agent notifications are two events, and both are delivered.

### A session with no shell: `NotifyOperator`

A session with a standing role — the project-home main — has no shell to run the CLI in, and its
launch exports no notify environment. It is offered the `NotifyOperator` exec tool instead
(`title`, `body_markdown`, `level?`, `sound?`, with the CLI's limits and levels), and its role prompt
names the tool rather than the command:

- **The same notification.** The daemon publishes it through
  `ActivityService.ReportOperatorNotification`, in process, so it is the same `AGENT` notification
  the CLI raises, authenticated the same way.
- **The credential stays in the daemon.** The exec-tool path has already authenticated the caller by
  its session token and read its role from its own record; the daemon then presents the `hook_token`
  that session's `.session.yaml` records. The tool takes no session argument, so a session notifies
  as itself only, and the token is never in the tool's answer or a log.
- **Refused, naming why.** A main whose agent does not declare `operator_notify`, or records no hook token, is
  refused with `NotifyOperator: this session has no hook token (only claude-cli and cursor-cli
  sessions can notify)`; nothing is published. A session without the role is not offered the tool.
- See [Project concept § Project-home tools](project-concept.md#project-home-tools).

Who cannot notify: a sandboxed claude-cli session (it has no hooks and no hook token), and a
standing-role main whose agent does not declare `operator_notify`.

## The drawer indicator

One dot per row, four states, evaluated in this order:

| State | Rendered | Condition |
|---|---|---|
| `disconnected` | grey, steady | the session is not active, whatever it last reported |
| `needs-input` | yellow, steady | a pending elicitation, **or** an attention notification newer than the last view |
| `working` | green, **fading in and out** | activity newer than the last view, within 30 seconds |
| `connected` | green, steady | alive, nothing outstanding |

**Viewing a session settles its dot.** Selecting a row marks its notifications seen; later activity
raises the blink again, and a later attention notification raises yellow again. Reaching a session
by deep link or Back does *not* settle it — a reload landing on a session should not clear an
indicator the operator never looked at.

**A pending elicitation is not dismissible by looking at it.** That flag is a persisted, unanswered
gate; clearing it on a glance would claim the operator had dealt with something they had not. It
stays yellow until the elicitation is actually answered.

**The blink stops on its own.** Activity older than 30 seconds settles to steady green with no
further signal, so a session whose agent died mid-turn stops claiming to be working.

**Reduced motion is respected.** Under `prefers-reduced-motion: reduce` the animation is disabled and
the dot stays fully opaque — a dot frozen mid-fade would read as a different state, not a still one.

## Delivery

One daemon-level **`ActivityService.StreamSessionNotifications`** subscription serves the whole
drawer, however many rows it shows — the request names no session. It is **live-only**: a replayed
backlog would raise indicators for turns that finished while the tab was closed.

**The feed is scoped to its subscriber.** The bus behind it is host-wide, so on a daemon serving
several operators the stream is scoped to the caller's OS user; a token that maps to no OS user is
refused, and a notification whose owner cannot be established is delivered to nobody.

**An embedding host adds its own subscriber.** A process that hosts the daemon in code registers
one with `RuntimeOptions::with_notification_subscriber`; it is offered every notification after the
two built-in subscribers, in registration order. Tddy Desktop uses this for
[native notifications](../desktop/tddy-desktop-tauri.md#native-notifications). The `tddy-daemon`
binary registers none.

**Idle and active transitions are machine signal.** When a status report moves a session's agent
across the line between mid-turn and not (source `became_idle` / `became_active`, `#automations` 1/4),
the daemon publishes the transition as `ACTIVITY` beside the status's own notification. The project
log keeps it, and watches match it as the kinds of the same names; Telegram, the drawer's stream,
Tddy Desktop and `ReadProjectNotifications` / `WaitProjectNotifications` skip it
([Project concept § Session idle and active events](project-concept.md#session-idle-and-active-events)).

## The project notification log

The stream is live-only; the **project notification log** is what a project-home agent reads instead
([Project concept § Waiting for notifications](project-concept.md#waiting-for-notifications)).

- A bus subscriber on every daemon appends each `ATTENTION_REQUIRED` notification — and each
  `trunk_commit`, `work_queue`, `became_idle` and `became_active` activity — to the log of the project its session belongs to, read from the session's record. A session of no project is skipped;
  one whose owner or record cannot be resolved is a delivery failure the bus logs.
- Each record names the orchestrator that started its session (`orchestrator_session_id`, from the
  session's changeset when the record is appended), so a reader can ask for its own sessions only.
- A record raised for an activity status carries that status (`activity_status`: `Done` or
  `WaitingForInput`), so a reader can tell a finished turn from a wait for input without parsing the
  text. Lines written before records carried it have none, and match neither of those two kinds.
- The log is also what an orchestrator's **session watches** read
  ([Project concept § Watching sessions](project-concept.md#watching-sessions)): a watch is a filter
  with its own position in the log, and the records it matches ride on the orchestrator's next tool
  answer. Nothing new is published for a watch.
- Records are numbered per project from 1 and never reused. The newest 1000 are kept per project.
- A `message` record — one session's message to another — is stored here too, beside the attention
  records, and read by its recipient's inbox watch and `ReadSessionMessages`, never by the operator
  surfaces above. It shares the window: an evicted, undelivered message is counted in `lost`.
- The log is persisted as JSON lines at `<data dir>/projects/<project_id>/notifications.jsonl` and
  replayed when the daemon starts, so numbering continues across a restart. Once the file holds twice
  the window it is rewritten to the window: written to a temporary file, flushed, and renamed over it.
  A damaged line is skipped with a warning; a file that cannot be read stops the daemon's start, since
  starting over it could reuse numbers.

## Guarantees

- A notification that cannot be delivered is logged, never propagated: reporting a hook still
  succeeds when a subscriber errors, and one subscriber's failure does not starve the others.
- Bot tokens, session tokens and hook tokens never appear in a notification's text or in a log line.
- A status re-reported without changing sends no second Telegram message (an agent-written
  notification is always sent), and a presenter
  elicitation reaches Telegram once — through its keyboard surface, never also as a bus alert.
- The drawer indicator does not depend on Telegram: which presenter modes wait on the operator is
  the daemon's own rule, so a daemon with no `telegram:` block lights a workflow session's dot for
  every elicitation, and a daemon with Telegram agrees with the chat on every mode.

## Known limitation

A workflow session **started from Telegram** does not yet raise a drawer indicator from its
presenter events; sessions started or resumed from the web do. Its Telegram surface is unaffected.

## Related

- **[telegram-notifications.md](telegram-notifications.md)** — the Telegram surface in full.
- **[../web/session-drawer.md](../web/session-drawer.md)** — where the indicator is rendered.
- **[../../../packages/tddy-session-activity/docs/session-notifications.md](../../../packages/tddy-session-activity/docs/session-notifications.md)** — implementation reference.
