# tddy-app-debug — the app debug tools' gate

The crate that owns the decision every `AppDebug*` session tool passes — used both to **offer** the
tools to a session and to **serve** a call, so the two can never disagree — and everything that
decision reads: eligibility, the settings section, the operator's session grants, the attached
dashboard windows and the write-ahead audit trail. Feature doc:
[app-debug-tools.md](../../../docs/ft/coder/app-debug-tools.md).

It is a library crate: `tddy-daemon` builds one `AppDebug` instance and wires it; `tddy-daemon-rpc`
serves tool calls through it. It depends only on workspace crates (`tddy-service`, `tddy-rpc`,
`tddy-daemon-kernel`, `tddy-daemon-auth-session-tokens`, `tddy-github`, the `tddy-projects` and `tddy-changeset` apis; plus `sha2`,
`tokio-stream` and `async-trait`, already in the tree) and adds no new external dependency.

## The interface (`api/`)

`//packages/tddy-app-debug/api:api` (`tddy_app_debug_api`, re-exported by this crate as `api`) holds
the port and the values that cross it, and no behaviour:

| Module | Holds |
|---|---|
| `tools` | `AppDebugTools`, the port the exec-tool handler is given: `offers`, `decide`, `finish`, `windows_for`, `ask`, `session_name`, `run_eval` |
| `admission` | `Principal`, `Caller`, `Grant`, `ToolCall`, `Admitted` |
| `audit_outcome` | `AuditOutcome` |
| `refusal` | `RefusalCode`, `Refusal` and its RPC status |
| `window` | `Target`, `PageDescription`, `WindowInfo`, `WindowAnswer`, `Outgoing`, `EvalCall` |

`src/tools.rs` implements the port for `AppDebug`, each method one call on the gate, the request
pump, the session source or the eval. `tddy-daemon-rpc` depends on the interface alone. The moved
names are not re-exported at the crate root: callers name `tddy_app_debug::api::…`.

## The one instance

`AppDebug` assembles the pieces from `AppDebugParts` and is **shared three ways** by the
composition root (`tddy-daemon`'s `runtime/mount_app_debug.rs`):

1. the exec-tool handler's offered-catalog widening and its app-debug arm
   (`tddy-daemon-rpc`, `attach_app_debug`);
2. the settings service's `app_debug_tools:` section
   (`tddy-daemon`'s `DaemonConfigServiceImpl::with_app_debug`);
3. the `app_debug.AppDebugService` entry, mounted beside the other RPC families.

All three read the same switch, the same grants and the same windows, because they hold clones of
the one `Arc<AppDebug>`. Grants and windows start empty by design: nothing survives a restart
(decision D8). A daemon built without a way to authenticate (no `github:` block) builds none —
nothing is then offered to any session, and the settings section is neither reported as a status
nor accepted.

| Piece | Responsibility |
|---|---|
| `Eligibility` | which of this daemon's **own** projects are tddy-coder projects: read per call from the live config and project registries |
| `SettingsHandle` | the live `app_debug_tools:` section, shared by every reader; the settings service replaces it after persisting an accepted update |
| `GrantStore` | the operator's per-session switches, **in memory only** — nothing is written to disk, so a restart revokes every grant and no file exists for same-uid code to forge |
| `WindowRegistry` | the operator's attached dashboard windows, the target attested by the transport |
| `RequestPump` | the daemon→page request path: per-window bounded queues, deadlines, the per-session rate limit and single-use answers (`#app-debug` n2) |
| `AppDebugGate` | `decide` / `offers` / `finish` / `windows_for` — the one decision (below) |
| `AuditLog` | the daemon-owned, write-ahead audit trail |
| `AppDebugServiceImpl` | the `app_debug.AppDebugService` RPCs over the instance |

## Eligibility (`eligibility.rs`)

- `normalise_git_url` reduces a git remote to `host/owner/repo`: scheme, `user@`, the `host:` form
  (distinguished from a `host:port` by an all-digit segment), a trailing `.git` and a trailing `/`
  dropped; the host lower-cased; the path's case kept. A string that names no host and path yields
  `None`.
- `ProjectSource` is the port eligibility reads: every project in this daemon's own registries,
  deleted ones included. The production source, `RegistryProjectSource`, reads every mapped OS
  user's `projects.yaml` under this daemon's data dir, through the `ProjectStore` port the daemon's wiring
  gives it — never the peer rows `ListProjects` fans in,
  which is what keeps a peer's project from making this daemon eligible.
- `Eligibility::eligible_projects` filters that set to live, non-deleted projects whose normalised
  `git_url` is in the list; `is_eligible` answers for one project id.

## The settings section (`settings.rs`)

`SettingsHandle` holds the running `app_debug_tools:` section behind an `Arc<RwLock<…>>`; a clone
sees every later adoption. `AppDebug::status()` computes what the Settings screen shows: the stored
switch, whether the daemon is eligible, `effective = enabled && eligible`, the URL list and the
eligible projects.

`AppDebug::apply_settings(caller, requested)` validates and adopts a section update, returning the
section to persist:

- an **agent principal** is refused (`permission_denied`), audited;
- turning the tools **on** while no project matches the requested list is refused
  (`failed_precondition`, nothing persisted), audited;
- an applied change is audited (`toggle` or `url_list`) **before** the section is adopted;
- adopting the section detaches every window when the tools went effectively off, and otherwise
  broadcasts the new effective state to every attached window.

## Grants (`grants.rs`)

`GrantStore` is a `Mutex<HashMap<session_id → Grant>>`: `grant` (replacing any earlier grant of the
same session), `revoke`, `get`, `list` (ordered by session id). A `Grant` records the session, the
project **as the daemon saw it at grant time**, the granting login and the time — the gate later
reads the project from the grant, never from the session's `.session.yaml`, which the session can
write. Which sessions a grant may be made for is decided by the `SessionSource` port
(`sessions.rs`): `SessionFacts` carries the project and an `orchestrator` flag read once, at grant
time, from the operator's own action; the production source, `SessionsDirSource`, reads
`.session.yaml` under the OS user's sessions base. Orchestrator and project-home sessions get no
switch.

## Windows (`windows.rs`)

A window's `Target` is **attested by the transport** its attach stream arrived on — never by what
the page says:

| Transport | Target |
|---|---|
| HTTP | `Browser` — a browser tab |
| the in-process IPC bridge | `Desktop` — the Tddy Desktop webview |
| LiveKit, Unix socket, pipe, gRPC, direct | **cannot attach a window** |

`WindowRegistry::attach` refuses an agent principal and a transport that cannot attach, mints the
daemon-side `window_id`, and answers the attach with a stream carrying `Availability` frames (the
first one carrying the state the tools are in). Dropping the stream — or the daemon dropping the
entry — detaches the window: the registry holds each window with the sender its stream answers on,
so `detach_all` (the tools went effectively off) and `broadcast_availability` both end the streams
of windows whose sender has gone. `windows_of(os_user)` lists only that user's windows, oldest
first; `get(window_id)` answers any user's window, so the gate can tell a missing window from one
that belongs to someone else.

## The gate (`gate.rs`)

`AppDebugGate::decide(call)` is the one decision, conditions 1–7 of the feature doc (condition 8,
the eval approval, is node n3's):

1. the tools are effectively on (stored switch **and** an eligible project);
2. the operator granted this session since the daemon started;
3. the grant's project is eligible now;
4. the caller is bound to the session — an agent token minted for it, or a user whose OS user holds
   the session;
5. the call is served here — a call naming another daemon's instance id (by either id a caller may
   address this daemon under) is refused, never forwarded to or from a peer;
6. a named window belongs to the session's OS user;
7. the `requested` audit record was written — decide writes it first and **refuses the call when
   that write fails**.

`offers(session_token, session_id)` evaluates conditions 1–4 for the offered catalog; listing is
not a call, so nothing is audited for it. `finish(admitted, outcome, result_json)` records how an
admitted call ended, with the result's size and SHA-256, under the admission's audit id.
`windows_for(admitted)` is the windows an admitted call may see.

The caller is resolved before anything is written, so every record names who held the token:
`CallerResolver` (`caller.rs`) verifies the token with the daemon's own keys, reads its **signed
principal** and session, and maps the login through the daemon's user mapping. The per-RPC
resolver ignores the principal, so the app debug tools read it themselves
(`TokenCallerResolver`); a refresh token is not an RPC credential and a relay token is not a
caller. `Principal::Agent { session_id }` is what makes a token an agent's, and what condition 4
binds to the request's session.

## The audit trail (`audit.rs`)

One JSONL file, `<tddy data dir>/audit/app-debug.jsonl`, inside a directory created mode `0700`,
written by its own writer because a failed write must be detectable — the `log` crate swallows
failures, and a call whose write-ahead record could not be written is **refused**
(`AuditLog::append` answers a `Refusal`). A record carries the `audit_id`, the phase
(`requested`, `completed`, `refused`, `denied`, `timed_out`, `failed`, plus `toggle`, `url_list`,
`grant`, `revoke` for settings and grant changes), who called (`principal`, `login`), the session,
project and `git_url`, the tool, the window id and target, the arguments as JSON with their
SHA-256 (for eval, the full script), the result's size and SHA-256, and the refusal's reason.
Retention is the daemon's regular log retention (D9): `rotate_at_startup` renames the file to
`app-debug.<ISO-8601>.jsonl` and keeps `max_rotated` earlier files, the same count the daemon's own
log files keep. `latest(limit)` reads the newest entries for the Settings view.

## The request pump (`pump.rs`)

`RequestPump` is the only path by which the daemon asks an attached window something and waits for
its answer (`#app-debug` n2; eval and state/DOM reuse it in later nodes). A window is **open** on
the pump from the moment its attach stream is handed back, with a sink that pushes frames onto that
stream; `close` — called when the page's stream ends or stops being read — fails every pending
request at once.

| Operation | Behaviour |
|---|---|
| `send(Outgoing)` | admits the request (window open, the session under its rate, the window's queue under its bound), mints a unique `request_id`, pushes the `Request` frame through the window's sink and waits for the matching answer up to `PumpLimits::deadline` (10 s). A deadline is refused `unavailable` ("timed out") and audited `timed_out` under the call's `audit_id`; the rate and bounds are refused `failed_precondition`; an unknown window is `not_found`. Every refusal the pump produces itself is audited by the pump, exactly once — the caller writes no second record |
| `send_with_deadline(Outgoing, deadline)` | `send` under its own deadline instead of `PumpLimits::deadline` (`#app-debug` n3: an eval's approval waits 60 s, its run 10 s); every other rule — the queue, the rate, the single-use answer, the auditing — is the pump's own, unchanged. `send` delegates to it. Returns the request as the window received it, its id minted, alongside the answer: the eval's two phases name each other's ids, and the desktop's native evaluation starts the approved script under the run's (`#app-debug` n5) |
| `dispatch_outgoing(Outgoing)` / `await_answer(dispatched, deadline)` (crate-private) | the two halves of `send_with_deadline` (`#app-debug` n5): the native eval's run phase dispatches the run to the page, starts the host's evaluation under the minted id, then awaits under the same deadline, single-use and auditing rules |
| `answer(window_id, request_id, answer)` | delivers a page's answer: looked up by `request_id` across all windows, accepted once, and **only from the window the request was sent to** — another window's answer is `permission_denied`, an unknown or already-answered id is `not_found` |
| `pending(window_id)` | how many requests the window has not answered |

The bounds live in `PumpLimits`: 10 s deadline, 16 pending per window, 10 requests per session per
second (a sliding one-second window). Request ids are minted the way audit ids are — wall-clock
millis plus a process-wide counter. The pump holds all state behind one `Mutex` whose critical
sections never await; waiting happens on a `tokio::sync::oneshot` per request.

## The eval approval phase (`eval.rs`, `#app-debug` n3)

`run_eval(tools, admitted, EvalCall)` runs one approved-per-call script evaluation in a window. The
gate has already admitted the call and written its `requested` record — the eval never re-decides;
it audits only the outcomes it produces itself, under the admission's `audit_id`.

- **Script cap.** A script over `SCRIPT_CAP_BYTES` (16 KiB) is refused `failed_precondition`,
  naming the cap, before the operator is asked anything.
- **Two single-use requests.** The approval is `ApproveEval` (script, session id and name, project
  id, principal) answered `EvalApproval { approved }` under `APPROVAL_DEADLINE` (60 s); only an
  approval runs `RunApprovedEval { approval_request_id }` — the approval's own minted request id,
  so the run is bound to the one approval that carried it — answered `EvalResult`
  (`value_json | error`) under `RUN_DEADLINE` (10 s). A prompt the window does not answer in time
  is the pump's `timed_out` refusal.
- **A denial is an outcome, not a fault.** `approved: false` is audited `denied` and refused
  `permission_denied`. An answer that is not an approval decision (or not an eval result in the run
  phase) is audited `refused` and refused `failed_precondition` — a page answering the wrong
  request is never misread.
- **The result.** A settled value over `RESULT_CAP_BYTES` (64 KiB) is refused
  `failed_precondition`, naming the cap — the daemon never truncates and never trusts the page's
  own cap. A value within it is audited `completed` and returned as the tool's JSON result. A
  script that threw or rejected is the eval's outcome too: audited `failed`, and returned as the
  tool's error message — a refusal of the eval it is not.
- **The prompt's session name.** `SessionFacts` (`sessions.rs`) carries the session's display
  name — the `.session.yaml` `display_name`, or the session id when it carries none — so the
  approval prompt names the session that asks.
- **The run's site (`native.rs`, `#app-debug` n5).** Before the operator is asked, the window's
  target picks the site: a browser tab runs its approved script in the page (unchanged); a desktop
  window runs it through the native evaluation when the daemon holds one — the `RunApprovedEval`
  request is dispatched to the page first, then the evaluator starts the script under the run's
  minted id, and the page answers over the pump exactly as a browser tab; a desktop window without
  a native evaluator is refused `failed_precondition` up front, before any prompt.

## The native evaluation port (`native.rs`, `#app-debug` n5)

`AppDebugNativeEvaluator::start(run_request_id, script)` is the host application's native webview
evaluation, handed to the embedded daemon by Tddy Desktop: it starts `script` in the dashboard
window as the approved run `run_request_id`, `Err` when the window could not evaluate at all — the
script's own outcome arrives as the page's answer, never through the port. `EvalSite` names where
an approved script runs (`InPage`, `Native`, `Unavailable`), and `eval_site(target,
has_native_evaluator)` decides: the browser is always `InPage`, a desktop window is `Native` only
with an evaluator and otherwise `Unavailable`. `AppDebug::with_native_evaluator` and
`native_evaluator()` are a builder and an accessor — not a new `AppDebugParts` field, so n1's
symbol is unchanged.

## The service (`service.rs`)

`AppDebugServiceImpl` serves `app_debug.AppDebugService`:

| RPC | Behaviour |
|---|---|
| `AttachWindow` | the operator's signed-in page attaches itself over its daemon transport; the target is read from the transport before anything the page sent, and the page's user agent, page path and capabilities are recorded as informational only. The window is opened on the request pump at attach: the registry's stream is drained into a fresh channel the page reads, the pump pushes its requests onto that channel, and the stream's end (the page left, or the tools went off) closes the window's route and fails its pending requests at once |
| `AnswerRequest` | a page's answer to a `WindowRequest` the pump sent it — user token only, delivered through the pump, which enforces the single-use, same-window rule |
| `SetSessionGrant` | grant or revoke one session — user token only, the session must be the caller OS user's ordinary session; the grant (or revoke) is audited |
| `ListSessionGrants` | the grants this running daemon holds — user token only |
| `ListAuditEntries` | the newest audit entries (default limit 100) — user token only |

Every method refuses a token carrying the agent principal, and every refusal is audited before it
is returned; an audit write that fails while recording a refusal is logged, but the refusal itself
stands.

## Composition (`tddy-daemon`)

`runtime/mount_app_debug.rs` builds the one `AppDebug` — settings from the config section (or its
default), `RegistryProjectSource`, `SessionsDirSource`, `TokenCallerResolver` over the daemon's
`SessionTokens` and user mapping, and an `AuditLog` whose `max_rotated` is read from
`log.rotation.max_rotated` (5 without the key) before `rotate_at_startup` runs — applies the host's
native evaluator from `RuntimeOptions` (`#app-debug` n5; `None` for every host but Tddy Desktop),
attaches it to the RPC handlers, keeps it for the settings service, and mounts the
`AppDebugService` entry beside the other families, so it rides HTTP `/rpc` and the desktop's IPC
bridge. See
[tddy-daemon's daemon-endpoint.md](../tddy-daemon/docs/daemon-endpoint.md) and
[tddy-daemon-rpc's architecture.md](../tddy-daemon-rpc/docs/architecture.md) for the two sides.

## Tests

- `tests/gate_conditions.rs`, `tests/window_routing.rs`, `tests/audit.rs`,
  `tests/request_pump.rs` — integration suites over the gate's conditions, the window registry's
  transport attestation, the audit's write-ahead ordering, rotation and refuse-on-failure, and the
  request pump's deadline, bounds and single-use answers, with in-memory sources.
- Unit tests beside the code: `eligibility.rs` (normalisation, eligibility, the own-registries-only
  source), `grants.rs`, `windows.rs`, `settings.rs`, `pump.rs` (the not-found, close, rate and
  minted-id behaviours of the request path).
