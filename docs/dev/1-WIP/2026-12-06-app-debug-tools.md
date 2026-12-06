# Changeset: App debug tools — gated session tools that reach the running dashboard

**Date**: 2026-12-06
**Status**: 🚧 In Progress (planning — streak pass 1; no code)
**Type**: Feature
**Complexity**: 5 — several crates and web packages, a new proto service, a security gate with
concurrency (request/answer pump, deadlines, live revocation), and a design that crosses the browser,
the daemon and the Tauri host. A whole-feature score of 5 is the warning the rubric names: the work
is decomposed into five nodes below, and each node is scored on its own.

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-tools-initial-discovery.md). State A below is
distilled from that file; grep traces and file dumps are not repeated here.

## Prerequisites

Every code issue and `docs/dev/todo/` entry this change runs into, with a verdict for each:

| Record | Verdict | Note |
|---|---|---|
| [`complexity-exec-tool-ports-list-exec-tools.md`](../../../packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-list-exec-tools.md) (unclaimed) | ⚠ During | The new family must not add a branch to `list_exec_tools`. It joins through `offered_catalog`'s existing widening step (beside `with_work_and_group_session_tools_offered_to`) |
| [`complexity-exec-tool-ports-stream-execute-tool.md`](../../../packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-stream-execute-tool.md) (unclaimed, regressed once) | ⚠ During | Dispatch goes through one `run_locally` family predicate. `stream_execute_tool` gains no lines |
| [`oversized-file-server.md`](../../../packages/tddy-tools/docs/code-issues/oversized-file-server.md) (`tddy-tools`, Restructure required) | ⚠ During | No code in `server.rs`. The new names reach agents as daemon-served tools in the **admitted** set (`project_home_remote_tool_defs` / `is_advertised`), never in the always-advertised set |
| [`oversized-file-mount-host.md`](../../../packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md) | ⚠ During | The new service is mounted from a sibling module, not by growing `runtime/mount_host.rs` |
| [`2026-11-21-jails-run-as-the-daemons-uid.md`](../todo/2026-11-21-jails-run-as-the-daemons-uid.md) | ℹ Answered (for this feature) | On Linux a jailed agent runs as the daemon's uid, which can write a daemon-owned store. Recorded under threat T12: the per-call eval approval in the operator's window holds regardless |
| [`2026-08-13-tokengenerator-generate-for-performs-no-authorization.md`](../todo/2026-08-13-tokengenerator-generate-for-performs-no-authorization.md) | — Unrelated in effect | LiveKit identities are not bound to a login. This design never trusts a LiveKit identity: LiveKit-reached tabs cannot attach |
| (no entry) the per-RPC resolver ignores the token `principal` | ⚠ During | Every new setter checks the principal itself. Fixing the resolver for every RPC is out of scope (TODO 1 below) |

`tddy-client-web`, `tddy-desktop` and `tddy-session-web` have no `docs/code-issues/` directory, so
they have not been analysed. That is not the same as clean.

## Affected Packages

| Package | Change |
|---|---|
| **new** `tddy-app-debug` (Rust library) | eligibility, gate, grant store, window registry, request/answer pump, audit, `AppDebugService` impl |
| [`tddy-service`](../../../packages/tddy-service/) | `proto/app_debug.proto`; `daemon_config.proto` gains `app_debug_tools` |
| [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) | `DaemonConfig.app_debug_tools` (`enabled`, `project_urls` seeded) |
| [`tddy-daemon`](../../../packages/tddy-daemon/) | wiring only; `daemon_settings.rs` / `daemon_config_service.rs` apply, redact, refuse and report eligibility; security headers on the served page (n3) |
| [`tddy-coder`](../../../packages/tddy-coder/) | `web_server.rs`: `frame-ancestors 'none'` + `X-Frame-Options: DENY` on the served bundle (n3) |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | `app_debug_tools` family module: defs, predicate, port-driven executor |
| [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) | offered-catalog widening and a `run_locally` arm that call into `tddy-app-debug` |
| [`tddy-desktop`](../../../packages/tddy-desktop/) | native evaluation port (`eval_with_callback` on window `main`) handed to the hosted daemon (n5) |
| [`tddy-client-web`](../../../packages/tddy-client-web/) | `src/appDebug/`: attach client, log capture ring buffer, mask control, state-reader registry, DOM query, eval runner |
| [`tddy-react-commons`](../../../packages/tddy-react-commons/) | `registerDebugStateReader` (n4), consumed by stores that opt in |
| [`tddy-web`](../../../packages/tddy-web/) | mounts the debug agent; banner; eval approval modal |
| [`tddy-workspace-web`](../../../packages/tddy-workspace-web/) | Settings **Debug tools** section |
| [`tddy-session-web`](../../../packages/tddy-session-web/) | per-session **Debug tools** switch on drawer rows under an eligible project |

## Related Feature Documentation

- PRD: [PRD-2026-12-06-app-debug-tools.md](../../ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md)
- [daemon-settings.md](../../ft/daemon/daemon-settings.md), [session-auth.md](../../ft/daemon/session-auth.md),
  [project-concept.md](../../ft/daemon/project-concept.md), [session-drawer.md](../../ft/web/session-drawer.md),
  [tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md), [local-web-dev.md](../../ft/web/local-web-dev.md),
  [managed-codebase-subagents.md](../../ft/coder/managed-codebase-subagents.md)
- Work item n60

## Summary

Sessions of tddy-coder repo projects get `AppDebug*` tools that reach the operator's running
dashboard window, either a browser tab or the Tddy Desktop webview. The tools tail DEBUG logs, read and
set the log mask, read registered app state, run CSS/DOM queries and evaluate scripts.

Three operator-only levels gate them, and the daemon evaluates all three:
- a Settings toggle, which exists only when a project matches a URL list;
- a per-session switch;
- for eval, a click in the target window.

Every call is written ahead to a daemon-owned audit log, and every failure refuses.

## Scope

- [ ] Eligibility by a Settings URL list (seeded, normalised, local projects only); the toggle renders
      and is settable only when eligible, and is effectively off otherwise
- [ ] Per-session operator grant, held in daemon memory only (no restart survives it), refusing agent tokens
- [ ] Window attach over the existing transports, scoped to the session's OS user, target attested by
      transport
- [ ] `AppDebugListWindows`, `AppDebugReadLogs`, `AppDebugGetLogLevel`, `AppDebugSetLogLevel`,
      `AppDebugReadState`, `AppDebugQueryDom`, `AppDebugEval`
- [ ] Per-call eval approval in the target window; browser in-page; desktop through the native webview
- [ ] Daemon-owned write-ahead audit and its Settings view
- [ ] Threat-model mitigations T1–T14 as listed in the PRD

## Technical Changes

### State A (current)

- **Tool availability** is decided by the daemon from session records: role (`.session.yaml`),
  work-queue access, roster `replaces:` and host env flags. Nothing reads project identity, OS or
  target. The offered set is re-read on every `tools/list`. Offered and executed must agree: an
  advertise predicate plus an execute-time refusal per family.
- **No channel from the daemon into a page.** The page is only an RPC client. The request/reply
  precedent is `StreamHostPrompts` + `AnswerHostPrompt`, which has an owner filter, a TTL, single use
  and `tx.closed()` teardown. Server streams run identically over HTTP Connect and the Tauri IPC
  envelope. There is no tab registry and no per-tab id in RPC.
- **Browser logging** is the npm `debug` mask only: `debugMask.ts`, `localStorage.debug`, the config
  `debug:`, `?debug=`. There is no capture and no level API. **Rust logging** is fixed at startup.
- **App state** lives in rxjs `createStore` stores, module singletons, class registries and React
  contexts. There is no global hook.
- **CSP:**
  - The desktop has `script-src 'self'`, with no `unsafe-eval`, so in-page eval is blocked there.
    Tauri 2.12's `WebviewWindow::eval_with_callback` is available but unused.
  - The daemon-served page has no CSP and no security headers.
- **Settings:** `DaemonConfigService.UpdateConfig` rewrites the daemon YAML atomically and carries
  only `livekit` and `listen`. It is gated by token *authentication* only.
- **Identity:**
  - `ProjectData.git_url` is free text: unverified on create (an existing directory is adopted) and
    editable by `UpdateProject`.
  - The per-RPC resolver ignores the token's signed `principal`, so an agent token acts as the
    operator.
  - An unsandboxed agent runs as the operator's OS user.
- **Audit:** per-session `tool-calls.jsonl`. It has no actor field, and a write failure is
  non-fatal.

### State B (target)

#### Settings and eligibility (daemon)

```yaml
app_debug_tools:
  enabled: false                       # stored; effective = enabled && eligible
  project_urls:                        # seeded when the key is absent; kept when enabled goes false
    - github.com/uppin/tddy-coder
    - github.com/wix-private/tddy-coder
```

- `normalise_git_url(&str) -> Option<String>`:
  - drops the scheme, the `user@` and the `host:` → `host/` form;
  - drops a trailing `.git` and a trailing `/`;
  - lower-cases the host;
  - keeps the path's case.
- `eligible_projects(daemon) -> Vec<ProjectRef>`: local registries of the mapped OS users, minus
  soft-deleted rows, whose normalised `git_url` ∈ list.
- `GetConfigResponse.app_debug_tools = { enabled (stored), effective, project_urls,
  eligible_projects[] }`.
- `UpdateConfig`:
  - refuses `enabled: true` when not eligible (`failed_precondition`, file byte-identical);
  - refuses *any* change to the section from an agent-principal token (`permission_denied`);
  - every applied change is audited.

#### `tddy-app-debug` (new library crate)

| Piece | Responsibility |
|---|---|
| `Eligibility` | the rule above, read per call from the live config and project registries |
| `GrantStore` | **in memory only** (D8): `{session_id → {project_id, granted_by, granted_at}}`; nothing is written to disk, so a daemon restart revokes every grant; kept but inert while the toggle is off; dropped when its session is deleted or ends |
| `WindowRegistry` | attached windows: `window_id` (daemon-minted), owner OS user + login, target (`browser` from HTTP, `desktop` from IPC), user agent, page path, capabilities, attached-at, the stream sender |
| `RequestPump` | bounded per-window queue; per-request deadline (10 s, eval approval 60 s); one pending eval per window; per-session rate limit; answers matched by request id, single use |
| `AppDebugGate` | one `decide(caller, session_id, tool, window?) -> Result<Admitted, Refusal>` used by both the offered-catalog hook and dispatch, with conditions 1–8 of the PRD |
| `AuditLog` | `<tddy data dir>/audit/app-debug.jsonl` (dir `0700`), its own writer (failures must be detectable — the `log` crate swallows them); write-ahead `requested` + outcome, refuse-on-failure; retention = the daemon's regular log retention (D9): rotated at startup to `app-debug.<ISO-8601>.jsonl`, keeping `log.rotation.max_rotated` (default 5) earlier files — reuse `tddy-log`'s rotation helper rather than a second policy |
| `AppDebugServiceImpl` | the proto service below |

```proto
service AppDebugService {
  // A signed-in page attaches with a USER token; agent tokens refused. Stream frames: Availability, Request.
  rpc AttachWindow(AttachWindowRequest) returns (stream AppDebugFrame);
  rpc AnswerRequest(AnswerRequestRequest) returns (AnswerRequestResponse);
  rpc SetSessionGrant(SetSessionGrantRequest) returns (SetSessionGrantResponse);   // user token only
  rpc ListSessionGrants(ListSessionGrantsRequest) returns (ListSessionGrantsResponse);
  rpc ListAuditEntries(ListAuditEntriesRequest) returns (ListAuditEntriesResponse); // user token only
}
```

#### Tool family (`tddy-tool-engine::app_debug_tools`)

- `app_debug_tool_defs()`, `is_app_debug_tool(name)`, and
  `execute_app_debug_tool(port: &dyn AppDebugPort, …)`.
- The engine owns the schemas; the daemon owns the gate (through the port).

#### Daemon RPC

- `offered_catalog`: after the existing widening, append `app_debug_tool_defs()` when
  `gate.offers(caller, session_id)`.
- `run_locally`: an `is_app_debug_tool` arm that calls `gate.decide` and then the port.
- Peer-forwarded app-debug calls are refused before forwarding.

#### Page agent (`tddy-client-web/src/appDebug/`)

- **Attach:** after sign-in, `AttachWindow` over the page's own daemon transport. A
  `failed_precondition` (not eligible, or off) ends the attempt until the next Settings save or reload.
- **While `Availability.on`:**
  - capture `debug` output (`createDebug.log` hook) and `console.*` into a 2,000-line ring buffer,
    redacted;
  - answer `Request` frames by capability.
- **On off or detach:** stop capturing, clear the buffer, remove the banner.

#### Desktop

- `tddy-desktop` hands the hosted daemon an `AppDebugNativeEvaluator`, the same way it hands it the
  notification subscriber.
- `start(request_id, script)` runs `WebviewWindow::eval_with_callback` on window `main` with a wrapper
  that hands the script, as an async function, to the page debug agent
  (`appDebug.runApproved(request_id, fn)`). The agent accepts only a request id it holds as an
  **approved, pending** eval, awaits the function, and answers the settled value (or the rejection)
  through n2's `AnswerRequest`, exactly as the browser path does (D10). The callback reports only
  whether the start succeeded; a synchronous throw in the wrapper comes back as a value.
- The CSP, the capability file and the IPC command set are unchanged.

### Delta (per package)

#### tddy-service
- **API**:
  - new `proto/app_debug.proto`;
  - `DaemonSettings.app_debug_tools = 3` (`enabled`, `project_urls`);
  - `GetConfigResponse.app_debug_tools` status (`effective`, `eligible_projects`).

#### tddy-daemon-kernel
- **Config**: `app_debug_tools: Option<AppDebugToolsConfig>`, seeded on read when absent.

#### tddy-app-debug (new)
- **Architecture**: the pieces in the State B table, depending on `tddy-service` (protos),
  `tddy-projects` (registries), `tddy-github` (token claims) and `tddy-daemon-kernel` (config, paths).
  No new external crate (`sha2` is already a workspace dependency).

#### tddy-daemon
- **Wiring**: mount `AppDebugService` from a sibling module of `runtime/mount_host.rs`, and hand the
  gate to `ExecToolRpcHandler`.
- **Settings**: `daemon_settings.rs` applies, redacts and refuses the section;
  `daemon_config_service.rs` checks the principal.

#### tddy-tool-engine / tddy-daemon-rpc
- **API**: the family module.
- **Integration**: one offered-catalog hook and one `run_locally` arm.

#### tddy-coder
- **Implementation**: security headers on the served bundle (n3).

#### tddy-desktop
- **Integration**: the native evaluator port (n5).

#### Web packages
- **UI**:
  - Settings section (`tddy-workspace-web`);
  - drawer switch (`tddy-session-web`);
  - banner and approval modal (`tddy-web`);
  - debug agent (`tddy-client-web`);
  - state-reader registration (`tddy-react-commons`).

## Decomposition — streak `#app-debug` (plan-streak pass 1)

**This is pass 1's prediction.** Pass 2 cuts the branches and writes each node's own PRD, changeset
and discovery companion. It is expected to revise some links.

### Nodes

| Label | Node (branch `feature/app-debug/<node>`) | Scope (vertical slice) | Owns | Complexity |
|---|---|---|---|---|
| **n1** | `windows` | Eligibility; Settings section (toggle + URL list, effective-off, refusal when ineligible); per-session grant + drawer switch; `AttachWindow` + banner; `AppDebugListWindows`; gate conditions 1–7; write-ahead audit + Settings audit view; agent-principal refusal on every setter | `tddy-app-debug` crate skeleton → `Eligibility`, `GrantStore`, `WindowRegistry`, `AppDebugGate`, `AuditLog`; `app_debug.proto` (`AttachWindow`, `SetSessionGrant`, `ListSessionGrants`, `ListAuditEntries`); `daemon_config.proto` section; `tddy-tool-engine::app_debug_tools` module with `AppDebugListWindows`; the offered-catalog hook + `run_locally` arm; web attach client, banner, Settings section, drawer switch | 5 — proto, 6+ packages, security gate |
| **n2** | `logs` | The request/answer path (`Request` frames, `AnswerRequest`, deadlines, bounded queues, rate limit); page log capture + redaction; `AppDebugReadLogs`, `AppDebugGetLogLevel`, `AppDebugSetLogLevel` | `RequestPump`; `AnswerRequest` RPC; capture ring buffer; mask control | 4 — concurrency, proto, two packages |
| **n3** | `eval-browser` | Approval modal (top-level only, Deny default, 60 s, one pending per window); in-page eval in a browser tab as an async function (settled value answered); the page agent's `runApproved(request_id, fn)` that n5 reuses; `AppDebugEval`; full-script audit; `frame-ancestors 'none'` + `X-Frame-Options: DENY` on the served page | approval protocol (an `approval` phase in the request), eval runner, served-page headers | 4 — security semantics across daemon + web |
| **n4** | `inspect` | State-reader registry + `AppDebugReadState`; `AppDebugQueryDom` (read-only, capped, redacted) | `registerDebugStateReader`, the DOM query runner, two tool defs | 3 — mostly one web package plus two tool defs on n2's path |
| **n5** | `eval-desktop` | Desktop eval: `eval_with_callback` starts the approved script inside n3's `runApproved`, so awaited results come back;  target-dependent routing of `AppDebugEval`; the desktop row of the capability matrix | `AppDebugNativeEvaluator` port + the `tddy-desktop` adapter | 3 — one adapter seam (Tauri) |

### Dependencies (behaviour needs marked ⇒)

```
n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5
```

- **n1 ⇒ n2:** n2's tests attach a window and pass the gate.
- **n2 ⇒ n3, n4:** both send `Request` frames and await answers through n2's pump.
- **n3 ⇒ n5:** n5 reuses n3's approval phase, `AppDebugEval` tool and `runApproved` (the awaited-result path); only the execution site
  differs.

### Placement and green waves

- **Units:** one stack, `stack windows`, with line n1 · n2 · n3 · n4 · n5. No node is standalone,
  because every node needs n1's gate.
- **Waves:** 1: n1 · 2: n2 · 3: n3, n4 · 4: n5.
- **Order inside wave 3:** blockers lead. n3 has 1 transitive dependent (n5); n4 has none.
- **Waves along the line:** 1 2 3 3 4. Non-decreasing ✓.
- **Flattening cost:** the real graph branches at n2 (n3 and n4). On the line, n4 sits under n5,
  which does not need it, so n5 cannot merge before n4. Accepted: n4 is the smallest node.
  - The alternative was to take n4 out into a follow-up PR once n2 merges, as its own one-node stack.
    That saves nothing while every node waits on n1/n2 anyway.

### Ownership rules (duplicate-development guard)

- **n1** owns every gate condition except the eval approval. Later nodes **must not** re-check
  eligibility, grants or the principal; they call `AppDebugGate::decide`.
- **n2** owns the only daemon→page request path. **n3, n4 and n5 must not** add another stream or
  RPC to carry requests.
- **n3** owns the approval phase, `AppDebugEval`'s schema and the page's `runApproved`. **n5** adds
  an execution site only: it starts scripts inside `runApproved` and never answers results itself.
- **n4** owns `registerDebugStateReader`. Stores opt in **in n4**, and only with non-secret slices.

### Draft PR contract (what pass 2 publishes first per node)

| Node | Commit 2 surface | Failing tests |
|---|---|---|
| n1 | `app_debug.proto` (n1 RPCs), `daemon_config.proto` section, `tddy-app-debug` public types (`Eligibility`, `AppDebugGate::decide`, `GrantStore`, `WindowRegistry`, `AuditLog`), `app_debug_tools::{app_debug_tool_defs, is_app_debug_tool}` | settings, gate, grant, routing, audit and web acceptance tests listed under n1 below |
| n2 | `AnswerRequest`, `Request` frame variants, `RequestPump` API, the page `LogCapture` API | pump deadlines/limits; log tail + redaction; mask set/reset |
| n3 | the approval phase in `Request`, the `AppDebugEval` schema, the page `EvalApproval` component props | approve/deny/timeout/framed; served-page headers |
| n4 | `registerDebugStateReader`, `AppDebugReadState` / `AppDebugQueryDom` schemas | reader allow-list; DOM query shape + redaction |
| n5 | `AppDebugNativeEvaluator` trait | desktop routing picks the native evaluator; a synchronous throw in the wrapper comes back as a value; an awaited result comes back settled |

## Implementation Milestones

- [ ] n1: eligibility + Settings section + grants + attach + list windows + audit, gate conditions 1–7
- [ ] n2: request/answer pump + logs + mask
- [ ] n3: eval approval + browser eval + served-page frame headers
- [ ] n4: state readers + DOM/CSS query
- [ ] n5: desktop eval through the native webview

## Testing Plan

- **Level:** integration for the daemon side, with an in-memory window: a test attaches through the
  real `AppDebugService` over the in-process RPC bridge and answers frames. This is not LiveKit; cheap
  in-memory RPC is the house rule.
- **Web side:** Cypress component tests for the UI and `bun test` for the page agent.
- **Desktop eval:** one wdio e2e under the `wdio` feature.

**What every gate test asserts:** the refusal *code* plus the reason text, **and** the audit record
for the same `audit_id`. A gate test without the audit assertion is incomplete.

### Acceptance tests

#### n1 `windows`
- [ ] **Integration** `packages/tddy-daemon/tests/app_debug_settings_acceptance.rs`:
  - `the_debug_tools_cannot_be_enabled_when_no_project_matches_the_url_list`: `failed_precondition`, YAML bytes unchanged.
  - `a_stored_enabled_flag_reads_back_effectively_off_without_an_eligible_project`
  - `the_url_list_is_seeded_with_the_canonical_remotes_and_kept_when_the_toggle_goes_off`
  - `an_agent_token_cannot_change_the_debug_tools_section`: `permission_denied`.
  - `a_peers_project_never_makes_this_daemon_eligible`
- [ ] **Unit** `packages/tddy-app-debug/src/eligibility.rs`:
  - `ssh_https_and_dot_git_forms_of_one_remote_normalise_to_the_same_entry`
  - `a_soft_deleted_project_is_not_eligible`
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_gate_acceptance.rs`:
  - `an_eligible_projects_session_is_offered_no_app_debug_tool_until_the_operator_grants_it`
  - `revoking_the_grant_removes_the_tools_from_the_next_listing_and_refuses_the_next_call`
  - `a_session_yaml_claiming_an_eligible_project_without_a_grant_is_refused`
  - `a_daemon_restart_leaves_no_session_granted`: grants are in memory only.
  - `an_agent_token_for_session_a_cannot_use_session_bs_grant`
  - `a_call_forwarded_by_a_peer_daemon_is_refused`
  - `turning_the_toggle_off_detaches_every_window_and_withdraws_the_tools`
- [ ] **Integration** `packages/tddy-app-debug/tests/window_routing.rs`:
  - `list_windows_returns_only_windows_of_the_sessions_os_user`
  - `an_agent_token_cannot_attach_a_window`
  - `the_target_is_taken_from_the_transport_not_the_page`
- [ ] **Integration** `packages/tddy-app-debug/tests/audit.rs`:
  - `every_call_writes_a_requested_record_before_dispatch_and_an_outcome_after`
  - `an_unwritable_audit_directory_refuses_the_call`
  - `grants_revokes_and_toggle_changes_are_audited_with_their_actor`
  - `the_audit_file_is_rotated_at_startup_keeping_the_logs_max_rotated_count`
- [ ] **Component** `packages/tddy-workspace-web/cypress/component/DaemonSettingsDebugTools.cy.tsx`:
  - the section is absent when ineligible;
  - the toggle reveals the seeded list;
  - edits are saved;
  - the list hides on off.
- [ ] **Component** `packages/tddy-session-web/cypress/component/SessionDebugToolsSwitch.cy.tsx`:
  - the switch appears only on ordinary sessions of eligible projects while effectively on;
  - flipping it calls `SetSessionGrant`.
- [ ] **Unit** `packages/tddy-client-web/src/appDebug/attach.test.ts`:
  - the banner and capture start only on `Availability.on`;
  - detach clears the buffer.

#### n2 `logs`
- [ ] **Integration** `packages/tddy-app-debug/tests/request_pump.rs`:
  - `an_unanswered_request_times_out_after_its_deadline_and_is_audited_timed_out`
  - `a_window_queue_beyond_its_bound_refuses_new_requests`
  - `an_answer_is_accepted_once_and_only_from_the_window_it_was_sent_to`
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_logs_acceptance.rs`:
  - `read_logs_returns_a_tddy_debug_line_logged_after_attach`
  - `set_log_level_changes_the_windows_mask_and_rejects_non_tddy_namespaces`
- [ ] **Unit** `packages/tddy-client-web/src/appDebug/logCapture.test.ts`:
  - `a_daemon_token_in_a_console_line_is_redacted`
  - `the_ring_buffer_keeps_the_newest_2000_lines_with_a_monotonic_cursor`
  - `a_mask_set_by_a_tool_is_not_persisted_across_reload`

#### n3 `eval-browser`
- [ ] **Component** `packages/tddy-web/cypress/component/AppDebugEvalApproval.cy.tsx`:
  - shows the script, the session and the warning;
  - Deny is focused;
  - Run runs it;
  - Deny refuses it;
  - 60 s refuses it (clock);
  - a framed mount auto-denies;
  - a second eval is refused while one waits.
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_eval_acceptance.rs`:
  - `an_eval_returns_only_after_the_window_approves_it`
  - `an_eval_that_awaits_returns_its_settled_value_and_a_rejection_as_an_error`
  - `a_denied_eval_is_refused_and_audited_with_the_full_script_and_its_hash`
- [ ] **Integration** `packages/tddy-coder/tests/web_server_frame_headers.rs`:
  - `the_served_dashboard_forbids_framing`

#### n4 `inspect`
- [ ] **Unit** `packages/tddy-client-web/src/appDebug/domQuery.test.ts`:
  - `a_selector_query_returns_tag_classes_box_and_the_requested_computed_styles`
  - `a_password_inputs_value_and_a_data_debug_redact_subtree_are_redacted`
  - `results_are_capped_at_the_requested_limit_with_the_total_match_count`
- [ ] **Unit** `packages/tddy-react-commons/src/debug/stateReaders.test.ts`:
  - `only_registered_readers_are_listed_and_readable`
  - `a_reader_result_over_the_cap_is_truncated_with_a_marker`
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_inspect_acceptance.rs`:
  - `query_dom_and_read_state_round_trip_through_an_attached_window`

#### n5 `eval-desktop`
- [ ] **Unit** `packages/tddy-desktop/src-tauri/src/app_debug_evaluator.rs`:
  - `the_wrapper_returns_a_thrown_error_as_a_value`
  - `a_desktop_target_routes_eval_to_the_native_evaluator`
  - `run_approved_refuses_a_request_id_that_is_not_an_approved_pending_eval` (in `packages/tddy-client-web/src/appDebug/evalRunner.test.ts`, owned by n3, exercised by n5's wrapper)
- [ ] **E2E (wdio)** `packages/tddy-desktop/e2e/appDebugEval.e2e.ts`:
  - with the release CSP, an approved eval whose script `await`s returns its settled value.

### Test level decisions

| Aspect | Level | Rationale |
|---|---|---|
| Gate, grants, eligibility, routing | Integration (in-process RPC) | The gate is one decision across offer and dispatch; it must be exercised through `ExecuteTool` / `ListExecTools`, not a function |
| Audit | Integration | Write-ahead ordering and refuse-on-failure are file-system effects |
| Page agent (capture, DOM, readers) | Unit (`bun test`) | Pure DOM / buffer logic |
| Settings, drawer switch, approval modal | Cypress component | UI behaviour, including the framed-mount and focus cases |
| Desktop eval | E2E (wdio) + unit | The CSP exemption can only be proven in a real webview |

## Decisions & Trade-offs

- **The gate is in the daemon, with one decision for offer and dispatch.** A gate placed in
  `tddy-tools` or the tool listing is bypassable, because an agent's token reaches every RPC.
- **The project comes from the grant, not from `.session.yaml`.** The session file is writable by the
  session's OS user.
- **The target is attested by the transport** (HTTP vs IPC), never self-reported.
- **Grants are in memory only (D8, operator).** No restart survives them: fail-closed, and there is
  no grant file for same-uid code to forge. The cost is re-granting after every daemon or desktop
  restart.
- **Desktop eval is native, not in-page.** Adding `unsafe-eval` to the release CSP would open eval
  to anything injected into the page. `eval_with_callback` stays under the daemon's control and the
  approval step. Awaited results (D10, operator) come back because the native call only *starts* the
  script inside the page agent, which answers the settled value over the shared answer path.
- **The mask a tool sets is window-scoped and not persisted.** The agent's experiments do not outlive
  the page.
- **The operator may also invoke the tools** from the Inspector Tools tab with a user token. This is
  allowed and audited as the operator. Eval still needs the click.
- **Orchestrator and project-home sessions get no switch.** Their `--allowedTools` is fixed at spawn,
  and they are read-only by design.
- **Audit retention follows the daemon's regular log retention (D9, operator)**: startup rotation and
  `log.rotation.max_rotated`, no separate setting.
- **The served page gains frame-blocking headers** (n3). They are needed for the approval modal (T8),
  and they also harden the dashboard generally.

## Open decisions (for the operator)

None. Resolved 2026-12-06: grants in memory only (D8), audit on the daemon's regular log retention
(D9), awaited eval results on both targets (D10).

## Technical Debt & Production Readiness

TODOs this plan records and leaves open; each becomes a `docs/dev/todo/` entry when the node that
meets it lands:

1. **The per-RPC resolver ignores the token principal** (`tddy-daemon-auth/src/auth/entry_parts.rs`).
   This feature checks the principal itself; every other RPC still treats an agent as the operator.
2. **`UpdateProject` / `CreateProject` accept agent tokens and unverified `git_url`s**, which feeds
   threat T4. Neither should accept the agent principal.
3. **Rust daemon/desktop log tail and runtime level** were deferred by decision D5. They need a
   runtime setter in `tddy-log` and per-user filtering of a shared log.
4. **Doc drift**: `project-concept.md` § Renaming says only the name is editable, but the code also
   accepts `git_url` and `main_repo_path`.

## Refactoring Needed

### From /ft-dev (acceptance test creation)
### From /red (TDD red phase)
### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

| Validation | Last Run | Status |
|---|---|---|
| /validate-changes | Not yet run | Pending |
| /validate-tests | Not yet run | Pending |
| /validate-prod-ready | Not yet run | Pending |
| /analyze-clean-code | Not yet run | Pending |

## TODO

- [x] Record initial discovery (`2026-12-06-app-debug-tools-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document) with the streak decomposition (pass 1)
- [x] Operator decisions D1–D10 recorded (open decisions resolved 2026-12-06)
- [ ] USER REVIEW — streak map
- [ ] Pass 2 — per node: branch, own PRD/changeset/discovery, draft PR, surface + failing tests, `gh stack link`
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
