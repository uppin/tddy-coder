# 2026-12-06 — App debug tools — n1 `windows`: eligibility, grants, attached windows, audit

**Type:** Feature

The root node of the `#app-debug` streak (#1160) ships the gate every later node's tools pass, and
everything that decision reads. Sessions of tddy-coder repo projects get `AppDebug*` tools that
reach the operator's running dashboard — a browser tab or the Tddy Desktop webview — offered only
under a gate the daemon evaluates on every listing and every call, written ahead to a daemon-owned
audit trail, failing closed on every refusal. Feature doc:
[app-debug-tools.md](../../ft/coder/app-debug-tools.md).

## What this node delivers

- **New crate `tddy-app-debug`** — the pieces of the gate:
  [architecture.md](../../packages/tddy-app-debug/docs/architecture.md).
  `Eligibility` (a project is eligible when it is a local, live project of this daemon whose
  normalised `git_url` is in the Settings URL list; the list is seeded with the canonical remotes
  when the config key is absent), `SettingsHandle` (the live section), `GrantStore` (per-session
  operator grants, in memory only — no restart survives one), `WindowRegistry` (attached windows
  whose target — browser over HTTP, desktop over the IPC bridge — is attested by the transport,
  never by the page), `AppDebugGate` (one `decide` for offer and dispatch, conditions 1–7 of the
  feature doc; the eval approval, condition 8, is n3's), `AuditLog` (daemon-owned, write-ahead,
  refuse-on-failure, rotated at startup on the daemon's regular log retention) and
  `AppDebugServiceImpl` (`AttachWindow`, `SetSessionGrant`, `ListSessionGrants`,
  `ListAuditEntries`, plus the `Availability` frame). Every setter refuses an agent principal.
- **`tddy-service`**: `proto/app_debug.proto`; `daemon_config.proto` gains the
  `app_debug_tools` section. **`tddy-daemon-kernel`**: `AppDebugToolsConfig` (`enabled`,
  `project_urls` seeded on read when absent).
- **`tddy-tool-engine`**: the `app_debug_tools` family module — `app_debug_tool_defs()`,
  `is_app_debug_tool`, the `AppDebugPort` seam and `execute_app_debug_tool`; the engine owns the
  names and schemas, the daemon owns the gate.
- **`tddy-daemon-rpc`**: `offered_catalog` appends the app-debug defs when the attached gate offers
  the session the tools (the one widening; `list_exec_tools` itself gains no branch); a
  `run_locally` family arm dispatches through the gate and the port; an app-debug call addressed at
  another daemon is refused **before** any peer forward, on the unary and the streamed path — the
  gate audits it, and even an admitted call is never forwarded.
- **`tddy-daemon`** (wiring only): `runtime/mount_app_debug.rs` builds the one `AppDebug` instance —
  shared by the settings service, the exec-tool handler and `AppDebugService`, so all three read the
  same switch, grants and windows — rotates the audit at startup on `log.rotation.max_rotated`,
  attaches it and mounts the service entry. `daemon_settings.rs` carries the section into the
  read-back settings; `DaemonConfigServiceImpl` reports eligibility and effective state in
  `GetConfig` and validates an update through `apply_settings` (agent refusal, ineligible-on
  refusal, audited, nothing persisted on refusal).
- **Web**: the attach client and the detached/attached banner
  (`tddy-client-web/src/appDebug/attach.ts`), the Settings **Debug tools** section with its audit
  view (`tddy-workspace-web`), the per-session **Debug tools** switch on drawer rows
  (`tddy-session-web`). Every piece renders only under an eligible, effectively-on daemon.

## Operator decisions at green (2026-12-06)

- A streamed `ExecuteTool` call addressed at a peer is refused pre-forward like the unary one —
  guard lines in `stream_execute_tool` (against its complexity record, measured below).
- The Settings audit view ships in this node, with its own component tests.

## Deferred restructuring

Deferred under the operator's standing instruction for this node: **no restructuring, no file
splits — record deferrals instead.**

- The four flagged oversized files: `exec_tool/ports.rs` 508 production lines, `exec_tool/project_home.rs`
  534, `runtime/mount.rs` 519 (records already carry this PR's rows); the fourth flagged file is
  generated `*_pb.ts` output, out of the budget's scope. The splits belong to a dedicated
  restructuring pass after the stack lands:
  [2026-12-06-app-debug-deferred-oversized-file-splits.md](../todo/2026-12-06-app-debug-deferred-oversized-file-splits.md).
- The function lengths `/analyze-clean-code` found in the new code, recorded here in place of the
  records a restructure would close: `gate.rs` `AppDebugGate::decide` 63 lines, `gate.rs`
  `AppDebugGate::check_conditions` 110 (budget 60), `service.rs` `attach_window` ~70 and
  `set_session_grant` ~95 — one refusal-record + audited-refusal construction repeated across them.
- The audit's startup-rotation policy is its own, not `tddy-log`'s shared helper: that helper is
  private and coupled to `LogConfig`'s own file outputs; sharing it is a cross-package change, so
  the audit trail keeps a second policy (and the literal `unwrap_or(5)` default beside it) until
  `tddy-log` exports a `rotate(dir, stem, ext, max_rotated)`-shaped helper.

## Code issues touched — final measurements

- `packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-list-exec-tools.md` —
  **72 lines, unchanged** (fn line to closing brace, `exec_tool/ports.rs:152`–`223`): the family
  joined through `offered_catalog`'s widening step, no branch added to `list_exec_tools` — the
  ⚠ During condition the changeset set. Row appended to the record.
- `packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-stream-execute-tool.md` —
  **90 lines** (fn line to closing brace, `exec_tool/ports.rs:61`–`150`), **grew by 3** for the
  pre-forward refusal guard, one early exit, no nesting change. The record already carries this
  row; re-measured and confirmed at this wrap.
- `oversized-file-exec-tool-ports.md`, `oversized-file-project-home.md` (`tddy-daemon-rpc`) and
  `oversized-file-mount.md` (`tddy-daemon`) — open, operator-deferred; left as measured.

## Scoped verification (touched packages only; whole-workspace health is CI's)

- `./test -p tddy-app-debug` — 29 pass / 0 fail.
- `bun test src` — `tddy-client-web` 163 pass / 0 fail; `tddy-workspace-web` 75 / 0;
  `tddy-session-web` 418 / 0.
- `cargo check -p tddy-daemon-rpc -p tddy-daemon -p tddy-tool-engine` — clean, no warnings;
  `cargo fmt --check` clean.
- `/validate-tests`: 68 tests across the branch's test files reviewed against fluent-tests
  (16 `tddy-app-debug` integration + 13 unit, 7 daemon-rpc + 4 daemon acceptance, 4 attach unit,
  2 + 6 Cypress component, 16 settings-form unit); 0 critical, 0 deferred.
- `/validate-prod-ready`: 38 production files checked, 0 blockers.

Every gate test asserts the refusal code plus the reason text, and the audit record for the same
`audit_id`.
