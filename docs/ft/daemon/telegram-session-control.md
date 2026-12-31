# Telegram session control (daemon library)

## Purpose

The **`tddy_telegram_control::telegram_session_control`** module defines the **inbound** side of Telegram-driven workflow control: command and callback parsing, plan text chunking for Telegram message size limits, presenter input byte encodings aligned with the web client, and the **`TelegramSessionControlHarness`** that both the daemon's teloxide dispatcher and the automated tests drive.

This surface is **distinct** from **[Telegram session notifications](telegram-notifications.md)**, which cover **outbound** status and elicitation hints from the daemon's observer path.

## Daemon binary (inbound)

When **`telegram.enabled`** is true, a non-empty **`bot_token`** is set, and the daemon can resolve **`sessions_base`** for the current OS user (`USER` → `~/.tddy`), **`tddy-daemon`** starts a **teloxide long-polling** dispatcher (**`telegram_bot`**) alongside the web/RPC server. It handles the commands in the table above, inline **Enter** / **Delete** / **More** session-list callbacks (`enter:…`, `delete:…`, `more:…`), recipe / **branch-worktree intent** / project / **integration-base branch** / agent pick callbacks (`recipe:…`, `intent:…`, `tp:…`, `tb:…`, `ta:…`), document-review callbacks (`doc:…`), elicitation select callbacks (`eli:s:…`), elicitation **Other** (`eli:o:…`), and multi-select shortcut callbacks (**`eli:mn:`** **Choose none**, **`eli:mr:`** **Choose recommended** when the presenter supplies non-empty **`recommended_other`** on the MultiSelect wire). **`/chain-workflow`** is handled on the **message** path like **`/start-workflow`**. Inline **`tcp:`** parent-picker callbacks (**`CB_TELEGRAM_CHAIN_PARENT`**) are parsed by **`parse_telegram_chain_parent_callback`** and applied in **`TelegramSessionControlHarness::handle_chain_parent_callback`**; the **`telegram_bot`** callback router dispatches **`tcp:`** first ( **`maybe_dispatch_tcp_chain_parent_callback`** ) so live operator taps resolve the child session directory and persist **`previous_session_id`** like the harness. Commands and callbacks that drive the running **`tddy-coder`** child use **`PresenterIntent`** over **localhost** on the port registered for that session (see **`packages/tddy-session-lifecycle/src/presenter_intent_client.rs`**). The same **`TeloxideSender`** / **`Bot`** instance is shared with outbound notifications.

## Telegram user ↔ GitHub identity

The library module **`tddy_telegram_control::telegram_github_link`** binds a **Telegram user id** to a **GitHub login** (JSON store on disk, HMAC-signed OAuth **`state`**, stub OAuth exchange for tests). **`resolved_os_user_for_telegram_workflow`** resolves the **`users.yaml`** mapping the same way as web OAuth flows.

**`TelegramSessionControlHarness::with_telegram_github_link`** accepts a mapping file path. When that path is set, **`handle_start_workflow`** requires a stored GitHub login for the Telegram **`user_id`** before it creates a session directory. If the user is not linked, the handler fails with a message that instructs the operator to complete GitHub linking (including reference to **`/link-github`** in the error text).

Full-daemon wiring (OAuth callback **`state`** validation on the HTTP side, **`TelegramWorkflowSpawn`** OS user from the mapping, and Telegram commands that start the browser OAuth flow) integrates with **`DaemonConfig`** and **`AuthService`** at the binary layer. Technical reference: **[telegram-github-link.md](../../../packages/tddy-telegram/docs/telegram-github-link.md)**.

## Commands

| Command | Description |
|---------|-------------|
| **`/start-agent <prompt>`** | Start any **CLI coding agent** the host's registry offers, seeded with `<prompt>`: **agent → project → branch → model** keyboards, then the daemon's generic start. See [CLI agent starts](#cli-agent-starts-start-agent-start-claude-start-cursor) below. |
| **`/start-claude <prompt>`**, **`/start-cursor <prompt>`** | The same start with the `claude` or `cursor` agent pre-picked: **project → branch → model**. |
| **`/start-workflow <prompt>`** | Create a new session. Bot presents **Recipe: tdd-small** and **More recipes…**; **More recipes** sends a second message with **tdd**, **bugfix**, **free-prompting**, and **grill-me** (compact `mr:` callbacks). Choosing a recipe writes **`changeset.yaml`**, then the operator picks **branch/worktree intent** (new branch from integration base vs work on an existing branch — see below), then a **project**, then an **integration base** (see below), then an **agent** when the daemon **`allowed_agents`** list is non-empty. |
| **`/chain-workflow <prompt>`** | Create a **child** session for stacked work: the first outbound step is a **parent session picker** (other sessions under the same **`sessions_base`**, newest first, excluding the new child id). Inline buttons use **`tcp:p:<parent_tail8>|s:<child_session_id>`** ( **`CB_TELEGRAM_CHAIN_PARENT`** prefix **`tcp:`**; `parent_tail8` = last 8 chars of parent session id — stable across list churn) within Telegram’s **64-byte** `callback_data` limit. A follow-on message presents the same **recipe** keyboard pattern as **`/start-workflow`**. Authorization and optional **Telegram ↔ GitHub** linking match **`handle_start_workflow`**. **`parse_telegram_chain_parent_callback`** decodes **`tcp:`** payloads (returns `(parent_tail8, child_session_id)`); **`handle_chain_parent_callback`** scans candidates by tail and persists **`previous_session_id`** on the child session. The live **`telegram_bot`** path routes **`tcp:`** callbacks through **`maybe_dispatch_tcp_chain_parent_callback`** (same harness behavior as integration tests). |
| **`/sessions`** | List sessions (10 at a time). Each session shows status, elapsed time, and workflow state. Paginated with a **"More"** inline keyboard button when more sessions exist. |
| **`/delete <session_id>`** | Delete a session. Bot sends SIGTERM/SIGKILL to the session process (if alive), removes the session directory, and confirms. |
| **`/submit-feature <session> <text>`** | Send feature description text to the running child presenter (**`PresenterIntent::SubmitFeatureText`**) when the workflow asks for it. |
| **`/answer-text <session> <text>`** | Free-text clarification answer (**`PresenterIntent::AnswerClarificationText`**). |
| **`/answer-multi <session> i,j,…`** | Multi-select clarification with 0-based indices (**`PresenterIntent::AnswerClarificationMultiSelect`**). |

### Concurrent elicitation (one Telegram chat, multiple sessions)

- **Per-chat queue:** The daemon maintains a **FIFO queue** of workflow session ids per Telegram chat. The **first** session in the queue holds the **active elicitation token** for that chat. Only that session receives full interactive treatment consistent with the “single visible question” policy for inbound and outbound Telegram.
- **Inbound gating:** **`eli:s:`**, **`eli:o:`**, **`eli:mn:`**, **`eli:mr:`**, and **`doc:`** (document-review) callbacks are accepted only when the callback’s session id matches the active token; other sessions receive a short alert. **`/answer-text`** and **`/answer-multi`** resolve the child gRPC target from the session key in the command, then apply the same active-token check before forwarding to **`PresenterIntent`**.
- **Plain-text follow-up (“Other”):** After the operator taps **Other** on a select clarification, the next non-command message in the chat is routed to the pending session when it matches the active token policy (see harness **`handle_elicitation_other_followup_plain_message`**).
- **Queue advancement:** After a successful step that completes the elicitation gate for the active session—including select confirmation, Other follow-up, multi-select shortcut answers (**`eli:mn:`** / **`eli:mr:`**), terminal document-review actions where applicable, and successful **`/answer-text`** / **`/answer-multi`**—the coordinator removes the completed session from the head of the queue and exposes the next session as active (when present).

### Session list behavior (`/sessions`)

- Sessions are listed **most recent first**, 10 per page.
- Each entry shows: short session label, status, workflow state, elapsed time.
- Each entry has inline keyboard buttons: **"Enter"** (connect to session workflow) and **"Delete"** (delete session with confirmation).
- When more than 10 sessions exist, a **"More"** button at the bottom loads the next page (offset-based pagination via callback data).
- The list reads from the same **`session_reader::list_sessions_in_dir_on`** and **`session_list_enrichment`** pipeline as **`ConnectionService::ListSessions`**, with `is_active` taken from the daemon's live set ([Session liveness](session-liveness.md)).

### Session deletion (`/delete`)

- Delegates to the same **`session_deletion::delete_session_directory_on`** logic as **`ConnectionService::DeleteSession`**.
- The processes the daemon holds for the session — its agent and its terminal tabs — are stopped before directory removal; the pid recorded in **`.session.yaml`** is not signalled, except for a `tool` session (see [Session liveness](session-liveness.md#known-limitations)).
- The session's room is closed first, through the `SessionRooms` port, before the directory goes.
- Bot sends a confirmation message after successful deletion.
- A `/delete` removes an agent session's git worktree as `ConnectionService::DeleteSession` does: the controller passes the host's coding-agent registry, so the worktree goes unless the agent's spec declares `keep_worktree_on_delete` (Cursor keeps its worktree). `workspace` sessions are unaffected (`#agent-tools` 19/19).

### Branch/worktree intent (`/start-workflow` after recipe)

- After a **recipe** is saved, the bot sends an inline keyboard with two options: **New branch + worktree** vs **Work on existing branch**. The choice is persisted immediately under **`changeset.yaml`** → **`workflow.branch_worktree_intent`** as **`new_branch_from_base`** or **`work_on_selected_branch`** (see **`BranchWorktreeIntent`** in **`tddy-core`** / workflow block in the changeset schema).
- **Callback_data** must stay within Telegram’s **64-byte** limit per button, so the wire format uses short tokens after the `intent:` prefix: **`intent:nb|s:<session_id>`** → `new_branch_from_base`, **`intent:ws|s:<session_id>`** → `work_on_selected_branch`. The session id is the daemon session directory name (typically a UUID).

### Integration base branch (`/start-workflow` after project)

- After a **project** is chosen (`tp:<proj_idx>|s:<session_id>`), the bot lists **Default (`<branch>`)** using **`effective_integration_base_ref_for_project`** (project registry **`main_branch_ref`**, else documented default **`origin/master`**), then up to **10** remote branches **`origin/...`** sorted by **most recent commit** (`git branch -r --sort=-committerdate`), exposed as **`list_recent_remote_branches`** in **tddy-core**.
- Callbacks: **`tb:0|p:<proj_idx>|s:<session_id>`** = use project default (no chain opt-in); **`tb:<n>|p:<proj_idx>|s:<session_id>`** with **`1 ≤ n ≤ 10`** = use the *n*th line from that sorted list. The choice is persisted to **`changeset.yaml`** as **`worktree_integration_base_ref`** when non-default; **`tddy-workflow-recipes`** / **`tddy-service`** worktree setup calls **`setup_worktree_for_session_with_optional_chain_base`** so the session worktree matches the selected base.

### Enter workflow

- **"Enter"** button on a session row connects to that session's workflow.
- Bot presents the current workflow state and available actions (plan review, elicitation responses, etc.) using inline keyboards.
- Presenter input from Telegram uses the same **`map_elicitation_callback_to_presenter_input`** encoding as the web client for legacy **`elicitation:`**-style payloads where applicable.

### Telegram-tracked session (inbound binding + replay)

- **`enter:<session_id>`** callbacks establish **per-chat tracking**: the Telegram **`chat_id`** binds to that workflow **`session_id`** inside a **`SharedTelegramTrackedSessionCoordinator`** shared with **`TelegramSessionWatcher`**, so outbound presenter keyboards and inbound elicitation gates agree on the operator’s chosen session.
- After a successful **Enter**, the control path **replays** pending presenter elicitation for that session when cached presenter state indicates an outstanding gate (test harnesses may attach a **`TelegramElicitationReplayBridge`** for the same replay contract without the full daemon graph).
- **Session delete** clears the tracked association when the deleted session id matches the chat’s tracked id. **WorkflowComplete** clears when the completed session matches the tracked pair.
- Integration coverage lives in **`packages/tddy-telegram-control/tests/telegram_tracked_session_acceptance.rs`** together with existing concurrent-elicitation and multi-select suites that bind tracking where full keyboards are asserted.

### Clarification (select, text, multi)

- **Single-select** (**`Select`**): the outbound notification lists each option on its own line in the message body; inline buttons use compact numeric labels. After the operator taps a button, the bot sends a **confirmation message** with the **full** chosen option text (label and description as defined by the presenter). The daemon resolves the choice via **`PresenterIntent::AnswerClarificationSelect`** on the child’s localhost gRPC port (see **`presenter_intent.proto`**).
- **Multi-select** (**`MultiSelect`**): the outbound path attaches an inline row with **Choose none** (**`eli:mn:<session_id>:<question_index>`**) and, when the presenter provides non-empty **`recommended_other`** on the clarification proto, **Choose recommended** (**`eli:mr:…`**). Each **`callback_data`** stays within Telegram’s **64-byte** limit. **Choose none** submits **`AnswerClarificationMultiSelect`** with empty indices and empty **Other**. **Choose recommended** submits empty indices and the cached **`recommended_other`** string as **Other** (no placeholder when the field is absent—the button is omitted).
- **Text** and index-based **multi-select** also use **`/answer-text`** and **`/answer-multi`** respectively (same **`PresenterIntent`** service).

### Document review on Telegram

When a session presents a document for **review / approve / reject**, the operator must see the **same document body on Telegram** as in the Virtual TUI or web, not only a one-line “review in the UI” hint:

- Send the **full document text** first (split across messages if needed; **`chunk_telegram_text`** applies to plain segments).
- Then send **Approve**, **Reject**, and **Refine** as an inline keyboard row (or the product’s equivalent labels aligned with the presenter), matching **[telegram-notifications.md](telegram-notifications.md)** — presenter stream: elicitation, document review.

Markdown adaptation for Telegram must respect **[message entities](https://core.telegram.org/api/entities)** rules (notably **UTF-16–based** offsets and lengths for styled spans). Prefer Bot API **`parse_mode`** with validated markup, or build **`entities`** explicitly after converting from session markdown.

## Library contents

| Area | Responsibility |
|------|----------------|
| **Commands** | **`parse_start_workflow_prompt`** extracts the prompt after a **`/start-workflow`** prefix. |
| **Callbacks** | **`parse_callback_payload`** recognizes recipe-style routing strings; recipe and intent selection merge into **`changeset.yaml`** inside the harness (**`parse_telegram_intent_callback`** for **`intent:`** payloads). |
| **Chunking** | **`chunk_telegram_text`** splits UTF-8 text with a newline and **`(continued)`** suffix on non-final segments when the byte budget allows continuation markers. |
| **Presenter bridge** | **`map_elicitation_callback_to_presenter_input`** produces **`PresenterInputPayload`** bytes matching the web encoding for single- and multi-select elicitation. Live workflows use **`PresenterIntent`** gRPC for answers and document actions. |
| **Persistence** | **`read_changeset_routing_snapshot`** reads **`recipe`**, **`demo_options`**, **`workflow.branch_worktree_intent`**, and **`run_optional_step_x`** from **`changeset.yaml`** for assertions. |
| **Harness** | **`TelegramSessionControlHarness`** creates a session directory under a configurable base path, sends an intro message with an inline recipe keyboard (test contract includes **`tdd-small`** labeling), applies recipe and intent callbacks to **`changeset.yaml`**, can show project/branch/agent pick keyboards when **`TelegramWorkflowSpawn`** is configured, sends plan review text in chunks via **`TelegramSender`**, and returns an explicit denial message for chat ids outside an allowlist. |
| **Test sender** | **`InMemoryTelegramSender`** (test support in **`packages/tddy-telegram-control/tests/support/`**) implements **`TelegramSender`** including **`send_message_with_keyboard`** (row-major **`(label, callback_data)`** per button); **`collect_outbound_messages`** exposes structured **`CapturedTelegramMessage`** rows for tests. |

## Configuration and security (harness)

The harness takes an **allowed chat id list** and a **sessions base directory** supplied by the caller. Unauthorized chats receive a plain-text denial and do not create session directories. Full integration with **`DaemonConfig`**, bot tokens, and **`chat_ids`** in **`daemon.yaml`** belongs to the daemon binary when inbound control is enabled there.

## Operational scope

The daemon binary runs **long-polling** inbound handling (see above). Durable **chat ↔ session** registry across restarts and full **`ConnectionService` / `StartSession`** automation from Telegram remain follow-up work where needed.

## CLI agent starts: `/start-agent`, `/start-claude`, `/start-cursor`

A Telegram CLI start is the daemon's **one generic start** — the same `StartSession` path a web
client takes — so a Telegram-started session is indistinguishable from a web-started one: the
agent's tool definition renders its argv, hooks file and hook token, MCP, provider route, tmux, git
identity and metadata, and the start's own [branch-conflict guard](session-branch-conflict.md)
answers for the branch. Telegram names no agent and reads no `claude_cli:` / `cursor_cli:` section:
the agents and their models come from the host's **coding-agent registry** (the built-in specs plus
`<tddyhome>/tools`).

### Commands

- **`/start-agent <prompt>`** — the **agent keyboard** first: one button per registry agent a CLI
  session can run (one that declares a session type with the `agent_cli` launch — `session_type_of`, `for_session_type`; see [Session types are declared](session-agent-roster.md#session-types-are-declared)), labelled by id, in id order.
  An agent dropped into `<tddyhome>/tools` is offered like a built-in. Payload
  `tsa:<agent_idx>|s:<session_id>` — an index into that list, because an agent id plus a session
  uuid would not fit Telegram's 64-byte `callback_data`.
- **`/start-claude <prompt>`**, **`/start-cursor <prompt>`** — shortcuts that pre-pick the `claude`
  or `cursor` agent and skip the agent keyboard.

### Steps

1. **Begin** (`handle_start_agent` / `handle_start_claude` / `handle_start_cursor`): authorization and
   the optional GitHub-link gate (as `/start-workflow`). A host with no coding agents is refused
   in the chat before anything is created ("this host has no coding agents installed: Telegram
   cannot start a claude-cli session"); a shortcut whose agent the registry does not offer is refused
   naming its session type. Otherwise a **pending session** is written: `changeset.yaml` with
   `initial_prompt`, `name` (first six words), `workflow.branch_worktree_intent:
   new_branch_from_base`, and — for a shortcut — the raw `session_type` routing marker, the session type the agent's spec declares.
   The chat is bound to it, and the **agent keyboard** (`/start-agent`) or the **project keyboard**
   (`tp:`, shortcuts) is sent.
2. **Agent pick** (`handle_telegram_agent_pick_callback`, `/start-agent` only): records the chosen
   agent's session type on the pending session, then sends the project keyboard. An index the
   registry's CLI agents do not reach is refused.
3. **Project callback**: the branch keyboard (unchanged).
4. **Branch callback** (`handle_telegram_branch_callback`): sets the integration base. An agent whose
   spec declares **`branch_name_required`** gets `workflow.new_branch_name = feature/<slug(name)>`;
   any other agent leaves the name to the start, which generates one. Then the **model keyboard**.
5. **Model keyboard** (`tcm:` callbacks): the chosen agent's spec models — `models.default` first,
   then `models.curated` without it — labelled by id (no spec declares labels). Payload
   `tcm:<model_idx>|p:<proj_idx>|s:<session_id>`; an out-of-range index is refused, never defaulted.
   An agent that offers no models and does not require one skips the keyboard and starts straight
   away; one that declares **`requires_model`** and offers none is refused naming it.
6. **Start** (`handle_telegram_model_pick_callback` → `start_pending_cli_session`): an
   `OperatorSessionStart` (OS user, project, session type, model, first prompt, branch choice) goes
   to the daemon through the **session-starter port** (`tddy_daemon_extensions::SessionStarter`),
   which asks the start to **reject** a held branch. Telegram bounds the call at 600 s; every step
   inside the start (worktree setup, a Cursor chat's mint) runs under its own deadline.
   - **Started**: the generic start created the session under its own id (it honours a requested id
     only for workspace sessions), so the pending directory is removed, the chat's tracking moves to
     the started session, and the chat is told its short id and how to attach (its LiveKit room when
     the metadata names one).
   - **Branch held**: nothing is created, and the **branch-conflict keyboard** is sent (below). The
     pending session stays, so the operator can choose again.
   - **Refused** (no session host bound, an unknown session type, an unresolvable agent binary): the
     refusal's message is sent to the chat; the pending session stays.

### Branch-conflict keyboard (`tbc:` callbacks)

The start's own guard reports the conflict — ownership and the first free `<branch>-<n>` come from
it, not from a copy in Telegram. Three buttons, payload `tbc:<choice>:<proj_idx>:<session_id>` (the
branch is re-read from the pending changeset, since it does not fit in 64 bytes):

| Button | Choice | Effect |
|--------|--------|--------|
| `Switch to <label>` | `sw` | Enters the owning session (binds the chat, as its Enter button does). The pending session is left un-started, as abandoning any picker mid-flow does — it is not deleted. |
| `New agent on <branch>` | `na` | Rewrites the changeset to `work_on_selected_branch` on that branch and clears `new_branch_name`, so the new session shares the owner's worktree, then continues to the model keyboard. |
| `Use <suggested>` | `sg` | Keeps `new_branch_from_base` under the first free `<branch>-<n>`, then continues to the model keyboard. |

The guard fires only for a named new branch, so an agent whose branch the start generates never
meets it.

### Identity

The start is keyed by the OS user Telegram already runs its sessions as
(`TelegramWorkflowSpawn::os_user`), through the daemon's os-user entry
(`LaunchSessions::start_session_for_os_user`). No session token is minted and none reaches the
agent — see [GitHub account in Telegram-started sessions](#github-account-in-telegram-started-sessions).

### Wiring

Telegram is built before the session host, so the daemon hands it a **`LateBoundSessionStarter`**
(`Registries::session_starter`) and binds the host's `HostSessionStarter` into it once the host
exists (`install_session_host`). Until then — and on a daemon that never binds one — a start is
refused `FAILED_PRECONDITION`, never queued. Telegram's registry is the daemon's one coding-agent
registry: `runtime::build` loads it once (`host_coding_agents`), before anything is assembled over
it, and hands the same instance to Telegram, the reserved-ids step and the session host. A registry
that does not load stops the daemon's start with the error, naming the file — Telegram is never
built over an empty one.

### Attach

A Telegram-started session gets LiveKit PTY exposure the way a web session does. PTY output is not
streamed into Telegram; attach via the web terminal or `tddy-tools pty-relay`.

## Tests

- **Unit tests** live in **`packages/tddy-telegram-control/src/telegram_session_control/callbacks.rs`** (`#[cfg(test)]`): parsers, chunking, presenter bytes.
- **Integration tests** live in **`packages/tddy-telegram-control/tests/telegram_session_control_integration.rs`**: start workflow, recipe **`changeset.yaml`**, branch/worktree intent keyboard and persistence, plan chunk markers, elicitation mapping, unauthorized denial, chain workflow parent picker and **`tcp:`** parent tap (**`telegram_chain_workflow_shows_parent_pick_first`**, **`telegram_chain_parent_tap_persists_previous_session_id_on_child`**, **`parent_candidates_page_for_chain_picker_excludes_child_and_caps_page`**, **`telegram_chain_parent_callback_rejects_invalid_child_session_id_segment`**).
- **Chain wiring / merge acceptance** lives in **`packages/tddy-telegram-control/tests/session_chaining_phase2_acceptance.rs`**, **`session_chaining_phase2_unit.rs`**.
- **TUI chain parity** lives in **`packages/tddy-tui/tests/chain_phase2_acceptance.rs`**, **`chain_phase2_unit.rs`**.
- **Telegram ↔ GitHub linking** integration and unit tests live in **`packages/tddy-telegram-control/tests/telegram_github_link.rs`** and **`telegram_github_link.rs`** (`#[cfg(test)]`): OAuth state round-trip, mapping persistence, unlinked **`handle_start_workflow`** error path, stub exchange.
- **Concurrent elicitation** scenarios (single chat, multiple sessions, active token) live in **`packages/tddy-telegram-control/tests/telegram_concurrent_elicitation_integration.rs`**.
- **Multi-select shortcuts** (outbound keyboards, parser, metadata gating) live in **`packages/tddy-telegram-control/tests/telegram_multi_select_acceptance.rs`**.
- **Telegram-tracked session gate and replay** live in **`packages/tddy-telegram-control/tests/telegram_tracked_session_acceptance.rs`**.
- **CLI agent starts through the spec launch** live in **`packages/tddy-telegram-control/tests/telegram_start_agent_from_spec.rs`** (a host with the built-in registry and stub agents named through each spec's `binary.env`): the claude argv, hooks file and hook token the spec renders; the cursor start with a minted chat id; an agent dropped into `<tddyhome>/tools`; the agent and model keyboards; a host without coding agents refused in the chat; the start guard's branch conflict.
- **`/start-claude` and `/start-cursor` routing** (pending session, keyboards, the started session replacing the pending one) live in **`telegram_start_claude_acceptance.rs`** and **`telegram_start_cursor_acceptance.rs`**; the branch-conflict keyboard and the 64-byte callback contract in **`telegram_branch_conflict_acceptance.rs`**; callback round-trips and the model and branch-name rules in **`whole/wiring-tests/tests/telegram_agent_choices_unit.rs`**; the no-agent-config source check in **`telegram_reads_no_agent_config.rs`**.

## GitHub account in Telegram-started sessions

A Telegram start has an OS user and a Telegram-to-GitHub-login link, but **no session token**, and a vault opens only by an owner's session token. A Telegram-started session therefore starts under the checkout's own identity and **no GitHub token is ever available to it**. When the project assigns an account, the session's chat is told, after the start message on the workflow and CLI agent paths, that the account's commits and the agent's GitHub tools are unavailable and why, and that starting from the web dashboard acts as the account; the same text is logged at `warn`. A project assigning no account is told nothing.

A project set to **Local gh** needs no vault, so a Telegram start of it acts as the host's `gh` login: the session's commits carry that login's identity and its GitHub steps read the token from `gh`, exactly as for a dashboard start. The chat is not sent the "start from the web dashboard" notice for these projects, since nothing is unavailable. If `gh` is missing or logged out on that host the session starts under the checkout's identity and the reason is logged. See [per-project GitHub identity](github-identity.md#local-gh).

## Related documentation

- **[telegram-notifications.md](telegram-notifications.md)** — outbound Telegram notifications and **`TelegramSessionWatcher`**.
- **[ConnectionService](../../../packages/tddy-daemon/docs/connection-service.md)** — session lifecycle RPCs used by other clients (referenced for context; Telegram control does not replace these APIs in the current library scope).
