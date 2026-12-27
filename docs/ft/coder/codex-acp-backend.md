# Codex ACP backend (`--agent codex-acp`)

**Product area:** Coder  
**Status:** Current  

## Summary

**tddy-coder** supports **`--agent codex-acp`**: a **`CodingBackend`** that speaks the **Agent Client Protocol (ACP)** to the **`codex-acp`** stdio agent (subprocess), alongside the existing **`--agent codex`** path that runs **`codex exec`** JSONL. Session resume uses ACP **`load_session`** with the identifier stored in the session’s **`codex_thread_id`** file—the same on-disk field **`codex`** uses—so workflow code treats **`codex`** and **`codex-acp`** consistently.

## CLI and configuration

- **`--agent codex-acp`** selects **`CodexAcpBackend`**.
- **`codex-acp` executable:** declared by **`codex-acp.yaml`** (`tddy-coding-agent-specs`), whose `binary.sibling_of: codex` resolves it as **`codex-acp` in the directory of the resolved `codex`** — so a `<tddyhome>/tools/codex.yaml` override that moves `codex` moves `codex-acp` with it. **`TDDY_CODEX_ACP_CLI`**, config **`codex_acp_cli_path`** or **`--codex-acp-cli-path`** name it outright. **`PATH` is not searched for `codex-acp`** (a change in `#agent-tools 11/12`, #800): one absent beside `codex` is refused, naming both.
- **OAuth helper:** the spec's `codex-acp-login` hooks adapter; it runs the resolved `codex` dep — the same **`codex`** binary resolution as **`--agent codex`** (**`TDDY_CODEX_CLI`**, **`--codex-cli-path`**, config, then **`PATH`**) to run **`codex login`** when ACP **`new_session`** / **`load_session`** fails with an auth-like error and **`session_dir`** is set. That reuses the **`BROWSER`** / **`codex_oauth_authorize.url`** contract documented for headless OAuth (see [Codex OAuth web relay](../web/codex-oauth-web-relay.md)).

## Behavior

- **Worker model:** dedicated thread, started on the backend's first command rather than at construction, **`tokio::LocalSet`**, **`ClientSideConnection`** over the child’s stdio (**`agent-client-protocol`** **0.10.4**, **`unstable`** feature for request builders).
- **Lifecycle:** **`initialize`** once, then **`new_session`** or **`load_session`** (resume), then **`prompt`** with merged Codex-style prompts (**`merge_codex_prompt_on`**).
- **Progress:** **`session_notification`** maps agent chunks, tool calls, and plan entries to **`ProgressSink`** (**`TaskProgress`**, **`ToolUse`**, **`TaskStarted`**).
- **Permissions:** **`request_permission`** auto-approves with a one-shot allow option when enabled.
- **Provider account:** with `--provider-route-path` the agent is spawned with the route's `-c model_provider…` overrides, the model as `-c model="<model>"` (`codex-acp` has no `-m`) and the key in `CODEX_PROVIDER_KEY` (the spec's `route.key_env`) — see [provider accounts § Tool sessions](../daemon/provider-accounts.md#tool-sessions).
- **Tests:** **`tddy-acp-stub`** can stand in for **`codex-acp`**; stub **`initialize`** advertises **`load_session`**. Integration coverage includes **`codex_acp_backend`** and **`acp_backend_acceptance`**.

## Coexistence with `--agent codex`

**Shared ACP driver:** `codex-acp` runs on the same ACP client driver as `claude-acp` and `opencode`
(see [OpenCode ACP backend § Behavior](opencode-acp-backend.md#behavior)): off a provider route the
requested model is set on the session and one the agent does not advertise is refused naming the
advertised ones; dropping the backend ends the agent process. The `codex login` retry above runs once
per failed session call, and a failed login is the error reported.

**`--agent codex`** is the JSONL **`codex exec`** integration, a headless turn rendered from `codex.yaml`. Operators choose per session whether to use ACP or JSONL; both backends share **`codex_thread_id`** persistence rules in **`workflow/task.rs`**.

## Related documentation

- [Coder overview](1-OVERVIEW.md) — backend selection
- [Implementation step](implementation-step.md) — goals and **`--agent`**
- [Session layout](session-layout.md) — session directory; **`codex_thread_id`**
- [Codex OAuth web relay](../web/codex-oauth-web-relay.md) — dashboard and **`codex_oauth_authorize.url`**
- [Codex OAuth relay (daemon)](../daemon/codex-oauth-relay.md) — validation helpers
- Implementation: **`packages/tddy-agent-backend/src/backend/codex_acp.rs`**
- [Agent Client Protocol](https://agentclientprotocol.com)
- [codex-acp](https://github.com/zed-industries/codex-acp) (stdio agent distribution)
