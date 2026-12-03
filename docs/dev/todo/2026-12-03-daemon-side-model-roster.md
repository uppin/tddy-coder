# 2026-12-03 — The agent ↔ model pairing is enforced only in NewSessionModal

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-12-03-new-session-modal.md (n34)

The AGENTS.md rule pairs each harness with one model family: Claude models in claude-cli, GPT in
codex-cli, GLM in cursor-cli, and Composer only when chosen explicitly. n34 applies it **in the web
modal only** (`tddy-session-create-web/src/modelRoster.ts`), by the operator's decision. Today the
daemon serves and accepts any model:
- `start_request_checks.rs` checks only that a model is present.
- `cursor.yaml` defaults to `composer-2.5` and curates GPT and Claude models.
- `agent --list-models` is served unfiltered.

So `/sessions/new`, the `StartSession` exec tool (orchestrators' `spawn_conversation`) and
Telegram can still start a harness on a model it should not run. The bundle also now holds agent
knowledge it otherwise avoids.

**Why deferred:** the operator chose modal-only enforcement for n34.

**What closing it takes:**
- A spec-declared allow-list per agent (`models.allow` patterns, `models.explicit_only`).
- Filter `list_command` output against it, and set cursor's default to `glm-5p3-flash`.
- Refuse a start naming a disallowed model (INVALID_ARGUMENT, naming the agent).
- Then delete `modelRoster.ts` in favour of the served list.
