# Changeset: App debug tools — n1 `windows`: eligibility, grants, attached windows, audit (#app-debug 1/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (pass 2 — planning docs committed; surface + failing tests pending a build slot)
**Type**: Feature
**Complexity**: 5 — new crate plus a proto service, six-plus packages (daemon, tool engine, daemon RPC,
three web packages), and the security gate every later node relies on. That 5 is the rubric's
warning. Every gate condition except eval approval has to land together, because a half gate fails
open, so this node cannot be split further without shipping a gate that does nothing.

This changeset is also the **feature-level design of record** for the streak `#app-debug`. State A,
the feature-wide State B, the decisions and the threat model live here and in this node's PRD. Each
later node's changeset covers only its own slice and refers back to n1 by its PR (#1160).

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-tools-initial-discovery.md). State A below is
distilled from that file; grep traces and file dumps are not repeated here.

## Prerequisites

Every code issue and `docs/dev/todo/` entry this change runs into, with a verdict for each:

| Record | Verdict | Note |
|---|---|---|
| [`complexity-exec-tool-ports-list-exec-tools.md`](../../../packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-list-exec-tools.md) (unclaimed) | ⚠ During | The new family must not add a branch to `list_exec_tools`. It joins through `offered_catalog`'s existing widening step (beside `with_work_and_group_session_tools_offered_to`) |
| [`complexity-exec-tool-ports-stream-execute-tool.md`](../../../packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-stream-execute-tool.md) (unclaimed, regressed once) | ⚠ During | Dispatch goes through one `run_locally` family predicate. `stream_execute_tool` gains the one pre-forward app-debug refusal guard (3 lines, operator decision 2026-12-06 — a streamed call addressed at a peer is refused here, not answered by the peer's own gate) |
| [`oversized-file-server.md`](../../../packages/tddy-tools/docs/code-issues/oversized-file-server.md) (`tddy-tools`, Restructure required) | ⚠ During | No code in `server.rs`. The new names reach agents as daemon-served tools in the **admitted** set (`project_home_remote_tool_defs` / `is_advertised`), never in the always-advertised set |
| [`oversized-file-mount-host.md`](../../../packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md) | ⚠ During | The new service is mounted from a sibling module, not by growing `runtime/mount_host.rs` |
| [`2026-11-21-jails-run-as-the-daemons-uid.md`](../todo/2026-11-21-jails-run-as-the-daemons-uid.md) | ℹ Answered (for this feature) | On Linux a jailed agent runs as the daemon's uid, which can write a daemon-owned store. Recorded under threat T12: the per-call eval approval in the operator's window holds regardless |
| [`2026-08-13-tokengenerator-generate-for-performs-no-authorization.md`](../todo/2026-08-13-tokengenerator-generate-for-performs-no-authorization.md) | — Unrelated in effect | LiveKit identities are not bound to a login. This design never trusts a LiveKit identity: LiveKit-reached tabs cannot attach |
| (no entry) the per-RPC resolver ignores the token `principal` | ⚠ During | Every new setter checks the principal itself. Fixing the resolver for every RPC is out of scope (TODO 1 below) |

`tddy-client-web`, `tddy-desktop` and `tddy-session-web` have no `docs/code-issues/` directory, so
they have not been analysed. That is not the same as clean.

## Affected Packages

Rows marked with a later node are listed so the feature's whole footprint is visible here; **n1 does not
touch them**.

| Package | Change |
|---|---|
| **new** `tddy-app-debug` (Rust library) | eligibility, gate, grant store, window registry, request/answer pump, audit, `AppDebugService` impl |
| [`tddy-service`](../../../packages/tddy-service/) | `proto/app_debug.proto`; `daemon_config.proto` gains `app_debug_tools` |
| [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) | `DaemonConfig.app_debug_tools` (`enabled`, `project_urls` seeded) |
| [`tddy-daemon`](../../../packages/tddy-daemon/) | wiring only; `daemon_settings.rs` / `daemon_config_service.rs` apply, redact, refuse and report eligibility; security headers on the served page (n3) |
| [`tddy-coder`](../../../packages/tddy-coder/) — **n3** | `web_server.rs`: `frame-ancestors 'none'` + `X-Frame-Options: DENY` on the served bundle (n3) |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | `app_debug_tools` family module: defs, predicate, port-driven executor |
| [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) | offered-catalog widening and a `run_locally` arm that call into `tddy-app-debug` |
| [`tddy-desktop`](../../../packages/tddy-desktop/) — **n5** | native evaluation port (`eval_with_callback` on window `main`) handed to the hosted daemon (n5) |
| [`tddy-client-web`](../../../packages/tddy-client-web/) | `src/appDebug/`: attach client, log capture ring buffer, mask control, state-reader registry, DOM query, eval runner |
| [`tddy-react-commons`](../../../packages/tddy-react-commons/) — **n4** | `registerDebugStateReader` (n4), consumed by stores that opt in |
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

The feature scope is in the PRD. **This node (n1)** delivers:

- [x] Eligibility by a Settings URL list (seeded, normalised, local projects only). The toggle
      renders and is settable only when eligible, and is effectively off otherwise
- [x] Per-session operator grant, held in daemon memory only (no restart keeps it), refusing agent
      tokens; the drawer switch
- [x] Window attach over the existing transports (HTTP and IPC), scoped to the session's OS user, with
      the target attested by the transport; the in-window banner
- [x] `AppDebugListWindows` behind gate conditions 1–7
- [x] The daemon-owned write-ahead audit and its Settings view
- [x] Threat-model mitigations T1–T6, T12–T14 (T7–T11 land with the nodes that add those capabilities)

## Responsibility

n1 owns the **gate** and everything a later node calls through it:
- `tddy-app-debug`'s `Eligibility`, `GrantStore`, `WindowRegistry`, `AppDebugGate::decide` (conditions
  1–7) and `AuditLog`;
- the `AppDebugService` RPCs `AttachWindow`, `SetSessionGrant`, `ListSessionGrants` and
  `ListAuditEntries`, plus the `Availability` frame;
- the `app_debug_tools` section of `DaemonSettings` / `GetConfigResponse`;
- the `tddy-tool-engine::app_debug_tools` family module with `AppDebugListWindows`;
- the offered-catalog hook and the `run_locally` arm;
- on the web: the attach client, the banner, the Settings section and the drawer switch;
- the `SessionSource` port (found in pass 2): a grant reads the session's project and orchestrator flag
  **once, at grant time**, from the operator's action; the gate later reads the project from the grant;
- `CallerResolver` / `TokenCallerResolver`: reads the token's signed principal itself, because the
  per-RPC resolver ignores it.

`tddy-app-debug` depends only on workspace crates: `tddy-service`, `tddy-rpc`, `tddy-daemon-kernel`,
`tddy-daemon-auth`, `tddy-github`, `tddy-projects`, `tddy-core` (plus `sha2`, `tokio-stream` and
`async-trait`, already in the tree). `tddy-daemon` and `tddy-daemon-rpc` depend on it; there is no cycle.

## Boundaries

n1 does **not**:
- send a request to a window. Its only tool reads the daemon's own registry. The daemon→page request
  path (`Request` frames, `AnswerRequest`, deadlines, queues) is n2's.
- capture logs, set masks, read state, query the DOM or evaluate anything (n2, n4, n3, n5).
- add the served page's frame headers (n3).
- touch `tddy-desktop`. The desktop attaches over IPC with no desktop change.

## Placement

**Streak:** `#app-debug` — n1 of 5
**Unit:** stack `windows` — position 1 of 5 (**n1** · n2 · n3 · n4 · n5)
**Base:** `master`
**Branch:** `plan/app-debug-tools`. It keeps its planning name: the operator made #1160 node n1, and
renaming a PR's head branch closes the PR.
**Why stacked:** every later node calls n1's gate and audit, and attaches through n1's window registry.

## Dependencies

None in the streak: n1 is the stack root.

## Draft PR contract

Published (commit 2, pass 2):
- `proto/app_debug.proto` with the n1 RPCs and the `Availability` frame; regenerated `*_pb.ts`;
- the `daemon_config.proto` section (`DaemonSettings.app_debug_tools`, `GetConfigResponse.app_debug_tools`);
- `tddy-app-debug`'s public types with `TODO(windows)` bodies: `AppDebug` + `AppDebugParts`,
  `Eligibility`/`normalise_git_url`/`ProjectSource`, `SessionSource`, `CallerResolver`, `GrantStore`,
  `WindowRegistry`/`Target::attested_by`, `AppDebugGate::{offers, decide, finish, windows_for}`,
  `AuditLog`, `Refusal`, `AppDebugServiceImpl`;
- `app_debug_tools::{app_debug_tool_defs, is_app_debug_tool, AppDebugPort, execute_app_debug_tool}`;
- seams: `ExecToolRpcHandler::attach_app_debug`, `RpcHandlers::attach_app_debug`,
  `DaemonConfigServiceImpl::with_app_debug`;
- web signatures: `attachThisWindow`, `SessionDebugToolsSwitch`, the Settings section's test ids;
- 31 approved acceptance tests and 24 unit tests, every one failing on `TODO(windows)`.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes. Its tests attach an in-memory window through its own service.
**Concurrent with:** none (wave 1 has only n1).
**Blocks:** n2 (`feature/app-debug/logs`), whose tests attach a window and pass n1's gate.

The streak's dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

- Stack `windows`: n1 · n2 · n3 · n4 · n5, waves 1 2 3 3 4.
- Flattening cost: n5 sits above n4, which it does not need.
- Ownership: n1 owns the gate, n2 the request path, n3 the approval phase, `AppDebugEval`'s schema and
  the page's `runApproved`, n4 `registerDebugStateReader`, n5 the native-evaluator port only.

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

### State B (feature target)

The whole feature's target, so each node's slice reads against one design. Pieces a later node owns
are marked with that node; the rest is n1's.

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
| `RequestPump` (**n2**) | bounded per-window queue; per-request deadline (10 s, eval approval 60 s); one pending eval per window; per-session rate limit; answers matched by request id, single use |
| `AppDebugGate` | one `decide(caller, session_id, tool, window?) -> Result<Admitted, Refusal>` used by both the offered-catalog hook and dispatch, with conditions 1–8 of the PRD |
| `AuditLog` | `<tddy data dir>/audit/app-debug.jsonl` (dir `0700`), its own writer (failures must be detectable — the `log` crate swallows them); write-ahead `requested` + outcome, refuse-on-failure; retention = the daemon's regular log retention (D9): rotated at startup to `app-debug.<ISO-8601>.jsonl`, keeping `log.rotation.max_rotated` (default 5) earlier files — reuse `tddy-log`'s rotation helper rather than a second policy |
| `AppDebugServiceImpl` | the proto service below |

```proto
service AppDebugService {
  // A signed-in page attaches with a USER token; agent tokens refused. Stream frames: Availability, Request.
  rpc AttachWindow(AttachWindowRequest) returns (stream AppDebugFrame);
  rpc AnswerRequest(AnswerRequestRequest) returns (AnswerRequestResponse);   // n2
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

#### Page agent (`tddy-client-web/src/appDebug/`) — attach + banner n1; capture n2; eval runner n3; DOM / state n4

- **Attach:** after sign-in, `AttachWindow` over the page's own daemon transport. A
  `failed_precondition` (not eligible, or off) ends the attempt until the next Settings save or reload.
- **While `Availability.on`:**
  - capture `debug` output (`createDebug.log` hook) and `console.*` into a 2,000-line ring buffer,
    redacted;
  - answer `Request` frames by capability.
- **On off or detach:** stop capturing, clear the buffer, remove the banner.

#### Desktop (**n5**)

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

As for State B: rows owned by a later node are marked; everything else is n1's.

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

#### tddy-coder (**n3**)
- **Implementation**: security headers on the served bundle (n3).

#### tddy-desktop (**n5**)
- **Integration**: the native evaluator port (n5).

#### Web packages
- **UI**:
  - Settings section (`tddy-workspace-web`);
  - drawer switch (`tddy-session-web`);
  - banner and approval modal (`tddy-web`);
  - debug agent (`tddy-client-web`);
  - state-reader registration (`tddy-react-commons`).

## Implementation Milestones

- [x] Eligibility + the Settings section (toggle, URL list, effective-off, agent refusal)
- [x] In-memory grants + the drawer switch
- [x] Window attach + banner + `AppDebugListWindows` through the gate (conditions 1–7)
- [x] Write-ahead audit + its Settings view

## Testing Plan

- **Level:** integration for the daemon side, with an in-memory window: a test attaches through the
  real `AppDebugService` over the in-process RPC bridge and answers frames. This is not LiveKit; cheap
  in-memory RPC is the house rule.
- **Web side:** Cypress component tests for the UI and `bun test` for the page agent.
- **Desktop eval:** one wdio e2e under the `wdio` feature.

**What every gate test asserts:** the refusal *code* plus the reason text, **and** the audit record
for the same `audit_id`. A gate test without the audit assertion is incomplete.

### Acceptance tests

- [ ] **Integration** `packages/tddy-daemon/tests/app_debug_settings_acceptance.rs`:
  - `the_debug_tools_cannot_be_enabled_when_no_project_matches_the_url_list`: `failed_precondition`, YAML bytes unchanged.
  - `a_stored_enabled_flag_reads_back_effectively_off_without_an_eligible_project`
  - `the_url_list_is_seeded_with_the_canonical_remotes_and_kept_when_the_toggle_goes_off`
  - `an_agent_token_cannot_change_the_debug_tools_section`: `permission_denied`.
- [ ] **Unit** `packages/tddy-app-debug/src/eligibility.rs`:
  - `ssh_https_and_dot_git_forms_of_one_remote_normalise_to_the_same_entry`
  - `a_soft_deleted_project_is_not_eligible`
  - `the_registry_source_lists_only_this_daemons_own_projects`: restated from the planned peer test (operator, 2026-12-06). Peer rows exist only in `ListProjects`' fan-out, which eligibility never calls.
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

The acceptance tests of n2–n5 live in those nodes' own changesets.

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
(D9), awaited eval results on both targets (D10). During green (2026-12-06): a streamed
`ExecuteTool` call addressed at a peer is refused pre-forward like the unary one (guard lines in
`stream_execute_tool`, against its complexity record); the Settings audit view ships in n1, with its
own component tests.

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
### From /green (implementation, 2026-12-06 — deferred, operator rule: no restructuring in this node)
- `service.rs` repeats the refusal-record + audited-refusal construction four times; one helper would
  serve all four (the `audited_refusal` method already exists — the record building is what repeats).
- `RegistryProjectSource` / `SessionsDirSource` duplicate the `sessions_base_for_user`-based path
  resolution both read their registries through.
- The five `Refusal → audited → Status` paths across `gate`/`service`/`lib.rs` could share one
  audited-refusal helper.
- Known wart, not a restructure: `AppDebug::apply_settings` adopts the section into the running
  daemon before the settings service writes the file, so a write failure after an accepted section
  leaves the running daemon ahead of its file until restart — the only seam the published
  `apply_settings` API allows.
### From /validate-changes
### From /validate-tests (2026-12-06 — deferred, operator rule: no restructuring in this node)
- Nothing deferred: the one finding (a fixed-sleep synchronisation in
  `packages/tddy-client-web/src/appDebug/attach.test.ts`) was fixed in place — the waits now
  resolve on the page's own `onChange` report with a 1 s failure deadline, assertions untouched.
### From /validate-prod-ready (2026-12-06 — deferred, operator rule: no restructuring in this node)
- `packages/tddy-app-debug/src/audit.rs:149` `AuditLog::rotate_at_startup` with
  `iso_8601_timestamp` + `civil_from_days` reimplements the startup-rotation policy
  `tddy-log/src/log_backend.rs:729` (`rotate_log_files`) already implements — the changeset's
  AuditLog row says "reuse `tddy-log`'s rotation helper rather than a second policy", but that
  helper is private and coupled to `LogConfig`'s own file outputs. Sharing it means exporting a
  `rotate(dir, stem, ext, max_rotated)`-shaped helper from `tddy-log` — a cross-package change,
  so the audit trail keeps its second policy for now.
- `packages/tddy-daemon/src/runtime/mount_app_debug.rs:34` `unwrap_or(5)` repeats `tddy-log`'s
  private `default_max_rotated()` (`log_backend.rs:218`) as a literal — fold it into the same
  shared helper as the bullet above.
### From /analyze-clean-code (2026-12-06 — deferred, operator rule: no restructuring in this node)
- `packages/tddy-app-debug/src/gate.rs:210` `AppDebugGate::check_conditions` — 110 lines (budget
  60); one linear guard list of conditions 1–6 — extract per-condition helpers (`the_tools_are_
  on`, `the_grant_holds`, `the_caller_is_bound`, …).
- `packages/tddy-app-debug/src/gate.rs:102` `AppDebugGate::decide` — 63 lines; shares the same
  extraction (its resolve/refuse and refused-record blocks are the repeated construction the
  /green bullet below already names).
- `packages/tddy-app-debug/src/service.rs:66` `attach_window` (~70 lines) and
  `service.rs:139` `set_session_grant` (~95 lines) — over the 60-line budget; the extractable
  part is the same refusal-record + audited-refusal construction the /green bullet names.

## Validation Results

| Validation | Last Run | Status |
|---|---|---|
| /validate-changes | 2026-12-06 | ✅ Pass — leak check clean (`origin/master..HEAD` carries this PR's commits only); no `TODO(windows)`/`unimplemented!` stubs remain in the node's surface; scope = this PR's packages only; two operator decisions recorded (streamed peer refusal added; Settings audit view implemented) |
| /validate-tests | 2026-12-06 | ✅ Pass — 68 tests across the branch's test files reviewed against fluent-tests (16 tddy-app-debug integration + 13 unit, 7 daemon-rpc + 4 daemon acceptance, 4 attach unit, 2 + 6 cypress component, 16 settings-form unit); 0 critical, 0 deferred; 1 warning fixed in place — `attach.test.ts`'s fixed-sleep synchronisation replaced by waiting on the page's own `onChange` report (`reported(n)`, 1 s failure deadline), assertions untouched. Verified: `./test -p tddy-app-debug` 29 pass / 0 fail; `bun test src` client-web 163, workspace-web 75, session-web 418 — all 0 fail |
| /validate-prod-ready | 2026-12-06 | ✅ Ready — 38 production files checked (12 test files excluded; no mock code, no dev fallbacks, no debug output in production paths; the 4 TODO markers in touched files sit on pre-existing, untouched lines); 0 blockers; 2 warnings deferred to Refactoring Needed (the audit rotation policy not shared with `tddy-log`'s private helper; the literal max-rotated default beside it), 2 fixed in place (the `ListSessionGrants` / `ListAuditEntries` / `SetSessionGrant` unresolved-token refusal records now name their tool; the duplicate `unix_ms_now` in `windows.rs` removed). Verified: `cargo check -p tddy-daemon-rpc -p tddy-daemon -p tddy-tool-engine` clean, no warnings; `cargo fmt --check` clean |
| /analyze-clean-code | 2026-12-06 | D — 4 must-refactor items, all function length and all deferred under the operator's no-restructuring rule (`gate.rs:102` `decide` 63 lines, `gate.rs:210` `check_conditions` 110, `service.rs:66` `attach_window` ~70, `service.rs:139` `set_session_grant` ~95); 5 needs-attention (41–60-line functions); 2 duplication findings fixed in place (`windows.rs` duplicate `unix_ms_now`; `the_windows_answer`'s inline target match → `Target::as_audit_str`); the 3 oversized files (>500 production lines) are pre-existing with open records — `ports.rs` 508 (+9 here), `project_home.rs` 534 (pre-existing), `runtime/mount.rs` 519 (+4 here) |

## TODO

- [x] Record initial discovery (`2026-12-06-app-debug-tools-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document) with the streak decomposition (pass 1)
- [x] Pass 2 commit 1 — node documents, draft PR #1160, stack registered
- [x] Operator decisions D1–D10 recorded (open decisions resolved 2026-12-06)
- [x] USER REVIEW — streak map (approved 2026-12-06)
- [x] Pass 2 commit 2 — contract published: surface + 31 acceptance tests + 24 unit tests, all failing on `TODO(windows)`; `*_pb.ts` regenerated, `scripts/generated-code.sh check` clean
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (31 tests approved 2026-12-06, f417d50b5)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
