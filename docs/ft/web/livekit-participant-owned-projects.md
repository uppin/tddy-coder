# LiveKit common room: owned project count

## Purpose

Operators viewing the **Connected participants** table in **tddy-web** (shared LiveKit room **`livekit.common_room`**) see how many projects each **server-class** participant has registered in the same **`projects.yaml`** layout **tddy-daemon** uses for the effective OS user, without opening disk or daemon RPC.

## Participant metadata

Server-side LiveKit participants publish JSON **local participant metadata** that includes:

- **`owned_project_count`**: non-negative integer — row count for **`projects.yaml`** under the configured registry directory (same file shape as **`tddy_daemon::project_storage`**).
- **`session`** (published by `tddy-coder` participants, and *(2026-08-30)* by `tddy-daemon` for a `claude-cli` session, which previously published none): an object carrying the running session's presence — `workflow_goal`, `workflow_state`, `elapsed_display`, `agent`, `model`, `activity_status`, `recipe`, `repo_path`, `pending_elicitation` — plus its **stack association**, `session_id`, `orchestrator_session_id`, `work_item_id` and `branch`. The web's sessions drawer overlays it onto sessions-list rows so active cross-host rows show goal/state/agent/model with no `ListSessions` fan-out, and the PR-Stack view joins on the association to find a planned PR's child running on another host — presence is the only signal that crosses a host boundary, since `ListSessions` answers for one daemon's own sessions tree. `work_item_id` lives **only** here and is deliberately not a `SessionEntry` field: it is needed exactly where a participant is live. Because the merge is shallow and there are now two publishers, the block's shape is owned by `tddy_core::session_participant_metadata` and every key is always emitted, empty where the publisher has nothing to say. See [Session Drawer Screen § Sessions list metadata from participants](session-drawer.md#sessions-list-metadata-from-participants), [Session Participant RPC & Metadata](../coder/session-participant-rpc.md) and [PR-Stack live status § Cross-host planned PRs](../coder/pr-stack-live-status.md).

Participants that omit a field (older agents) are indistinguishable from "no value" in the UI: the **Projects** column shows an em dash (**—**) and a missing **`session`** block leaves the row on its `ListSessions`-sourced metadata.

Metadata updates are **shallow-merged** at the top level so **`owned_project_count`**, **`codex_oauth`**, and **`session`** coexist in a single JSON document on each **`set_metadata`** call.

## Web dashboard

**`ParticipantList`** renders a **Projects** column with **`data-testid`** pattern **`participant-owned-project-count-{identity}`** (identity segments sanitized for test ids). **`useRoomParticipants`** maps LiveKit **`Participant.metadata`** into an optional **`ownedProjectCount`** and listens for **`ParticipantMetadataChanged`** so counts refresh with the same event stream as other presence fields.

## Coder and LiveKit transport

**`tddy-livekit`** exposes **`LiveKitParticipant::connect(..., projects_registry_dir: Option<Watched>)`**. When **`Some(Watched { fs, path })`** is supplied, a background task re-reads the registry on a **30-second** interval and republishes the merged metadata. **`spawn_local_participant_metadata_watcher`** shares a **`metadata_publish_lock`** with those publishers so concurrent updates do not overwrite unrelated keys.

Callers that pass **`None`** for **`projects_registry_dir`** do not publish **`owned_project_count`**.

## Related documentation

- **[Web terminal / common room](web-terminal.md#shared-livekit-room-livekitcommon_room)** — where the presence table appears
- **[`participant-metadata.md`](../../../packages/tddy-livekit/docs/participant-metadata.md)** — **`tddy-livekit`** technical reference
- **[Daemon project concept](../daemon/project-concept.md)** — per-user project registry
