# App debug tools — reach the running dashboard from a tddy-coder session

**Type**: Enhancement (new capability)
**Work item**: n60
**Status**: Shipped — nodes n1 (`windows`, #1160), n2 (`logs`, #1161), n3 (`eval-browser`,
#1162), n4 (`inspect`, #1163) and n5 (`eval-desktop`, #1164) of the `#app-debug` streak

## Affected features

- **Primary**: [Managed codebase subagents / session tools](managed-codebase-subagents.md) — the
  `AppDebug*` session-tool family, offered by the daemon under a gate no other family has.
- [Daemon settings](../daemon/daemon-settings.md) — a **Debug tools** section: master toggle and a
  list of git URLs, rendered only when this daemon hosts a matching project.
- [Session drawer](../web/session-drawer.md) — a per-session **Debug tools** switch on session rows
  under an eligible project; the Inspector **Tools** tab shows the new calls like any other.
- [Project concept](../daemon/project-concept.md) — a project is *eligible* when its `git_url`
  matches the list; no new project field.
- [Tddy Desktop (Tauri)](../desktop/tddy-desktop-tauri.md) — the webview is a debug target; eval
  runs through the native webview, not the page (the release CSP keeps `script-src 'self'`).
- [Session auth](../daemon/session-auth.md) — RPCs that refuse an **agent-principal** token, the
  first ones outside token renewal to do so.
- [Local web dev](../web/local-web-dev.md) — the browser `debug:` mask becomes readable and
  settable per window by a tool, and the served dashboard forbids framing.

## Summary

Sessions of **tddy-coder repo projects** get tools that reach the operator's **running** tddy-web
dashboard — a browser tab or the Tddy Desktop webview — to read its DEBUG logs, read and change its
log mask, read registered app state, run CSS/DOM queries, and evaluate scripts in it. Everything is
**off by default**, gated in the daemon, scoped to the operator's own windows, written to a
daemon-owned audit trail, and **fails closed**. Script evaluation additionally needs the operator's
click in the target window for every call.

## Background

Developing tddy-coder with tddy-coder means the agent changes the dashboard it is being watched in,
then asks the operator to open DevTools, copy console lines and report what the page shows. The
agent cannot see the one thing it is changing. The dashboard has a `debug`-package log mask
(`tddy:term:*`, `tddy:rpc:*`, …) that only DevTools can change, and nothing captures its output.

The capability is dangerous: a script evaluated in the dashboard runs with the operator's sign-in —
it can read the access and refresh tokens and the vault unlock key in `localStorage` and call every
RPC as the operator. An agent token authenticates as the operator on every RPC (the per-RPC resolver
ignores the signed `principal`), `git_url` is free text an agent token can edit, and an unsandboxed
agent runs as the operator's OS user. The design therefore puts every decision in the daemon, takes
no identity from anything an agent can write through the daemon, and is explicit about what it
cannot defend against.

## Decisions (operator, 2026-12-06)

| # | Question | Decision |
|---|---|---|
| D1 | Which sessions? | Every session of an eligible project **that the operator switched on**; the gate is a guard-rail plus audit (not a boundary) against an unsandboxed agent running as the operator's own OS user |
| D2 | Eval authorisation | **Per-call approval in the target window**: script, session and project shown, **Run** / **Deny**, no answer in 60 s = denied |
| D3 | What makes a project "tddy-coder"? | A **list of git URLs in Settings**, seeded with the canonical remotes, editable while the toggle is on and **kept when it is off** |
| D4 | Hardening against spoofing | A **per-session switch** in the drawer's project list that only the operator can flip — agents have no way to toggle it |
| D5 | Log scope | **Page logs only** (JS); Rust daemon/desktop log tail and level are a follow-up |
| D6 | Toggle visibility | The Settings toggle renders and is settable **only when a tddy-coder repo is among this daemon's projects**; otherwise the server refuses to set it and treats any stored value as **off** |
| D7 | DOM | The agent can run **CSS/DOM queries** (read-only) |
| D8 | Grant lifetime | Grants are **in memory only** and survive **no** restart: a daemon restart (or a desktop app restart) revokes every grant |
| D9 | Audit retention | The daemon's **regular log retention**: rotated at startup, keeping `log.rotation.max_rotated` earlier files (5 by default), like the daemon's own log files. There is no separate setting |
| D10 | Awaited eval results | Eval returns **awaited** results on **both** targets: a script may `await`, and the settled value (or rejection) is what comes back |

## Eligibility — which projects count as tddy-coder

- The daemon config carries `app_debug_tools.project_urls`, **seeded** with
  `github.com/uppin/tddy-coder` and `github.com/wix-private/tddy-coder` when the key is absent.
- URLs are compared **normalised**: scheme (`https://`, `ssh://`, `git@host:`), user, trailing `.git`
  and trailing `/` dropped, host lower-cased — so `git@github.com:uppin/tddy-coder.git` and
  `https://github.com/uppin/tddy-coder` are one entry.
- A project is **eligible** when it is a **local** project of this daemon (a row in one of this
  daemon's users' registries — never a peer's row from `ListProjects` fan-out), not soft-deleted, and
  its normalised `git_url` is in the list.
- The daemon is **eligible** when at least one project is.

## The Settings section (D3, D6)

- **Debug tools** appears on the daemon Settings screen **only when the daemon is eligible**. With
  no eligible project the section does not render, and `UpdateConfig` refuses to turn the toggle on
  (`failed_precondition`, config file unchanged).
- A stored `enabled: true` on an ineligible daemon is reported and treated as **off** (the
  *effective* value), and is not rewritten.
- With the toggle **on**, the section shows the URL list (add / remove). With it **off** the list is
  hidden but **kept** in the file. Emptying the list makes the daemon ineligible, so the section
  disappears and the tools are off. (Recovery: re-add a URL in the YAML, or remove the key so the
  seed applies again.)
- The section names the eligible projects, so the operator sees what the list matched.
- Turning the toggle off takes effect at once: every attached window is detached, every pending
  request fails, every agent stops being offered the tools.

## The per-session switch (D1, D4)

- Under an eligible project in the drawer's project list, each **ordinary** session row (not a
  project-home or orchestrator session) carries a **Debug tools** switch, off by default, visible
  only while the toggle is effectively on.
- Switching it on records a **grant**: session id, the project id **as the daemon sees it at grant
  time**, the operator's login, the time. Grants live **only in the daemon's memory**: never on
  disk, never in the session directory or `.session.yaml` (D8).
- Switching off revokes at once. A grant dies with its session (deleted or ended), is void while
  its project is not eligible, and **does not survive a daemon restart**: after any restart every
  switch reads off and the operator switches sessions on again. Grant and revoke are audited.

## The tools

Offered to a session **only while every gate condition holds** (§ Gate), and appearing or
disappearing live — the daemon's offered set is read on every tool listing.

| Tool | What it does |
|---|---|
| `AppDebugListWindows` | The operator's windows attached to this daemon: window id, target (`browser` / `desktop`), transport, user agent, page URL path, attached-since, capabilities |
| `AppDebugReadLogs` | Tail a window's captured log lines from a cursor: `debug`-namespace output and `console.*` (level, namespace, time, text), redacted |
| `AppDebugGetLogLevel` | The window's current `debug` mask and the namespaces seen so far |
| `AppDebugSetLogLevel` | Set or reset the window's mask (`tddy:*` namespaces only). Window-scoped and **not persisted**: a reload restores the configured mask |
| `AppDebugReadState` | List the registered state readers, or read one (JSON, size-capped). Only readers the app registers explicitly; never token stores |
| `AppDebugQueryDom` | Read-only CSS selector query (optional root): match count, plus per element up to the limit: tag, id, classes, attributes, text excerpt, bounding box, visibility, and up to 20 computed-style properties the caller names. Password inputs' values and `data-debug-redact` subtrees are redacted |
| `AppDebugEval` | Evaluate a script in the window **after the operator clicks Run there**. The script is an async function body, so it may `await`. Returns the **settled** JSON result (size-capped), or the thrown or rejected error, within 10 s of Run |

## The windows (scoping to the operator's own)

- A signed-in dashboard page **attaches** to its own daemon with a **user** token (agent tokens are
  refused) over a server stream. It does this over HTTP in a browser and over the IPC bridge in the
  desktop. The daemon learns the target from the **transport the stream arrived on**, not from the
  page.
- While attached, the window shows a **banner**: debug tools connected, with a count of requests
  served, a list of the last 20 (tool, session, time, outcome), and **Detach this window**.
- A request goes only to a window whose login maps to the **same OS user** as the session. Other
  users' windows are never listed and never addressed.
- Tabs reaching this daemon through LiveKit (a peer daemon's UI, the common room) **cannot attach**,
  and requests forwarded from a peer daemon are refused.

## The request path (node n2)

Every tool that asks a window something — the log tools, the inspect tools and the eval —
goes over the window's own attach stream: the daemon pushes a `Request` frame onto it, and the page
answers with `AnswerRequest` over the same service. `RequestPump` (in `tddy-app-debug`) is that one
path:

- **Deadline.** A request waits up to 10 s for its answer; an unanswered one is refused as timed
  out, and the timeout is audited under the call's `audit_id`.
- **Bounds.** A window holds at most 16 unanswered requests — one more is refused. A session sends
  at most 10 requests per second (a sliding one-second window), refused before anything reaches the
  window.
- **Single use, addressed.** An answer is accepted once, and only from the window the request went
  to; a second answer, or one from a different window attached by the same user, is rejected.
- **Every outcome audited.** The pump writes the request path's own outcome records — `timed_out`
  for deadlines, `refused` for the bounds — so an outcome is never audited twice.
- **A window that walks away fails at once.** When the page drops its attach stream, or the tools
  go effectively off, the window's pending requests fail immediately instead of waiting out their
  deadlines.

The page answers log requests from its own capture and mask (below); a request it does not own is
left for the node that owns it.

## App state and the DOM query (node n4)

- The state readers are an **allow-list**: a store registers a named reader returning its non-secret
  slice (`registerDebugStateReader` in `tddy-react-commons/debug`); nothing is reachable by walking
  objects, and token, vault and credential stores never register. A second registration of a name
  replaces the first; the unregister function removes it.
- `AppDebugReadState` without a name lists the registered readers, sorted; with a name it reads one:
  the slice as JSON, capped at 64 KiB — a longer result is cut and ends with a truncation marker. A
  reader that throws answers an error value, so one broken store does not fail the tool.
- The first readers: `sessions.runtime` (the mounted session runtimes — which are attached, which is
  focused, and each one's byte counters), `connections.providers` (the registered connection wires,
  in precedence order), `notifications.registry` (each session's activity, attention and seen
  moments), `agent.activity` (each session's activity counts and transcript cursors — never message
  bodies).
- `AppDebugQueryDom` runs a **read-only** CSS selector query, optionally inside the first element
  another selector matches. It answers the total match count and, per element up to the limit
  (default 20, at most 50): tag, id, classes, attributes (values cut to 200 characters; a password
  input's `value` redacted), a text excerpt (≤ 200 characters), the bounding box, visibility, and up
  to 20 computed-style properties the caller names. A `data-debug-redact` subtree reports no text
  and no attribute values. An invalid selector is refused (`SyntaxError`), and nothing in the page
  changes.
- The page answers both from its own document and reader registry (`tddy-client-web`'s answerer); the
  same page code serves a browser tab and the desktop webview, because neither capability evaluates
  code.

## Log capture and the log mask (node n2)

While a window is attached with the tools effectively on, its page captures:

- **What**: every `debug`-namespace line the page logs and every `console.*` call it makes, each
  with its level, namespace, time and text.
- **The buffer**: a 2,000-line ring buffer that keeps the newest lines; the cursor is monotonic
  across the page's lifetime, so `AppDebugReadLogs` tails from where a previous read stopped.
  Detaching clears the buffer. A `ReadLogs` without a limit answers with a 200-line default page.
- **Redaction**: a line is redacted **before it is stored** — daemon session tokens (`v2.…`) and
  `Bearer …` values become `<redacted>`; a line without secrets is stored verbatim.

The mask (`AppDebugGetLogLevel` / `AppDebugSetLogLevel`):

- A tool may set only `tddy:*` namespaces — the daemon refuses anything else (`invalid_argument`)
  before the window is reached, and the page refuses again at its own boundary.
- The mask is **window-scoped and not persisted**: it never touches `localStorage`, so a reload
  restores the configured mask (config `debug:`, `?debug=`, or the per-browser override). `reset`
  restores it without a reload.
- The empty mask is valid and switches every namespace off — until reload.

## Eval approval (D2)

- The target window shows a modal with the full script, the session name and id, the project and the
  requesting principal, and a warning that the script runs with the operator's sign-in. The buttons
  are **Run** and **Deny**, and **Deny** is focused.
- If there is no answer in 60 s the request is **denied**. Only one eval may wait per window; a
  second is refused at once by the page's eval runner while one waits for the operator.
- The approval only renders in a **top-level** window: a framed dashboard auto-denies. The daemon's
  served page carries `frame-ancestors 'none'` / `X-Frame-Options: DENY`.
- **Browser tab**: the approved script runs in the page as an async function, and its settled value
  is answered. **Desktop**: the release CSP stays unchanged. The approved script runs through the
  native webview's evaluation, which the page CSP does not govern. The native evaluation only starts
  the script and hands its promise to the page's debug agent under the daemon-minted request id. The
  agent answers with the settled value over the same answer path every other request uses, so
  awaited results come back on both targets (D10).

## Browser eval (node n3)

The approval and the run are **two requests on n2's path, each single-use** — a request is answered
once, so one request cannot carry both the decision and the result:

1. `ApproveEval` (the script, the session id and name, the project id, the principal) is answered
   with `EvalApproval { approved }` under the 60 s approval deadline; the pump's timeout counts as a
   denial.
2. Only when approved does `RunApprovedEval { approval_request_id }` follow — naming the approval's
   own minted request id, so a run is bound to the one approval that carried it — answered with
   `EvalResult` (`value_json | error`) under the 10 s run deadline.

The daemon refuses a script over 16 KiB before the operator is asked, and a result over 64 KiB of
JSON instead of truncating it; the page enforces the same cap at its own boundary. A denial is
audited `denied` and refused `permission_denied` to the agent; a script that threw or rejected is
the tool's error (audited `failed`), not a refusal of the eval. The page's runner runs only what an
approved, pending run names — exactly once — so a replayed or unapproved run request id is an error
without code running.

The dashboard the daemon serves carries `Content-Security-Policy: frame-ancestors 'none'` and
`X-Frame-Options: DENY` on **every** response — the bundle, the SPA routes, `/api/config` and
`/rpc` — so a hostile page cannot frame an eval prompt into invisible clicks (T8).

## Desktop eval (node n5)

In the Tddy Desktop webview the release CSP keeps `script-src 'self'` with no `unsafe-eval`, so the
page cannot compile the approved script. Where an approved script runs is the **target's** decision
(`eval_site` in `tddy-app-debug`), made before the operator is asked:

- **A browser tab runs it in the page** (n3) — whatever the daemon holds.
- **A desktop window runs it through the host's native evaluation** when the host handed one over:
  Tddy Desktop hands `TauriNativeEvaluator` to the embedded daemon at startup
  (`RuntimeOptions::with_app_debug_native_evaluator`), and the run phase sends the
  `RunApprovedEval` request first — the page records the run — then starts the script through
  `eval_with_callback` on window `main`. The evaluated wrapper calls the page's
  `window.__tddyAppDebug.runApproved(<run id>, async () => { …script… })` (the hook
  `tddy-client-web` installs while the window is attached), a synchronous throw comes back as an
  error value rather than lost, and the run id is embedded as a JSON string so a quote in it cannot
  close the call. The page answers the settled value over the same request path as a browser tab,
  so awaited results come back identically (D10).
- **A desktop window on a daemon without a native evaluator is refused** (`failed_precondition`)
  before the operator is asked — an approval for a script that cannot run is a prompt clicked for
  nothing, and the page is never sent an in-page run its CSP would block.

The native call only *starts* the script; the native callback reports the hand-over's own outcome
only. The script's real outcome is the page's answer, gated and audited exactly like n3's.

## Audit trail

- **Daemon-owned**, append-only JSONL at `<tddy data dir>/audit/app-debug.jsonl` (directory
  `0700`). It is written by its own writer, because write failures must be detectable. Retention is
  the daemon's **regular log retention** (D9): the file is rotated at daemon startup to
  `app-debug.<ISO-8601>.jsonl`, and `log.rotation.max_rotated` earlier files are kept (5 by default),
  exactly as for the daemon's own log files.
- Each request writes a `requested` record **before** dispatch. If that write fails, the call is
  **refused**. When the request ends, a second record with the same `audit_id` records the outcome:
  `completed`, `refused`, `denied`, `timed_out` or `failed`.
- Fields:
  - time and phase
  - session, project and its `git_url`
  - actor: principal (agent or user) and login
  - tool
  - window: id, target, transport and user agent
  - arguments: for eval the **full script** and its SHA-256
  - outcome
  - result size and SHA-256
  - approval decision and its time
  - refusal reason
- Toggle changes, URL-list edits, grants and revokes are recorded the same way, with their actor.
- The session's own **Tools** tab keeps showing the call (`tool-calls.jsonl`) as it does for every
  tool.
- The Settings section shows the latest audit entries: who, what, which window and the outcome.

## Capability matrix

| Capability | Browser tab — any OS (Chrome/Edge, Firefox, Safari) | Tddy Desktop — macOS (WKWebView) | Tddy Desktop — Linux (WebKitGTK) | Tddy Desktop — Windows | Tab via LiveKit / peer daemon |
|---|---|---|---|---|---|
| List windows | ✅ | ✅ | ✅ | ⛔ not shipped (`./install --desktop` is macOS + Linux) | ⛔ cannot attach |
| Read logs | ✅ in-page capture | ✅ | ✅ | ⛔ | ⛔ |
| Get / set log mask | ✅ | ✅ | ✅ | ⛔ | ⛔ |
| Read app state | ✅ registered readers | ✅ | ✅ | ⛔ | ⛔ |
| CSS / DOM query | ✅ in-page | ✅ | ✅ | ⛔ | ⛔ |
| Eval | ✅ in-page, after approval (the served page has no CSP blocking it) | ✅ native webview evaluation, after approval (CSP unchanged) | ✅ same | ⛔ | ⛔ |

- **What varies by row:** whether evaluation is in-page or native depends on the **target**, not on
  the OS. The OS matters only for whether Tddy Desktop ships at all.
- **Background tabs:** capture keeps running. Answers may slow to the browser's 1 s timer floor, and
  the eval prompt waits for the operator.
- **Unsupported capability:** if a window does not support a capability (an older page build, or a
  target without it), the call is refused, naming the capability and the window. The tool is not
  hidden: the offered set is per session, and the capabilities are per window.

## What stays the same

- No tool family changes, and no session that is not explicitly granted sees anything new.
- The release desktop CSP, the Tauri capability file and the IPC command set stay as they are. No
  devtools feature is enabled in release.
- The `debug:` mask in the daemon YAML stays the configured default; the per-window override set by a
  tool lives only until reload.
- `GetClientConfig` (ungated) carries nothing new.

## Gate (one decision, evaluated by the daemon on every call and every tool listing)

The tools are offered and served only when **all** hold. Any unreadable input means **no**.

1. **Effective on**: stored `app_debug_tools.enabled` **and** the daemon is eligible.
2. **Grant**: the operator granted this session since the daemon last started (in-memory grants).
3. **Project**: the grant's project is eligible *now*: local, not deleted, `git_url` in the list. The
   session's project is taken from the grant, never from `.session.yaml`.
4. **Caller is bound to the session**: either the token's signed `principal: agent` with
   `claims.session_id == request.session_id`, or the connection-attested session of the sandbox tool
   IPC. An operator invoking from the Tools tab with a user token is allowed and audited as the
   operator.
5. **Served here**: the call was not forwarded from a peer, and the target window is attached
   directly to this daemon.
6. **Window**: owned by the session's OS user, and supporting the capability.
7. **Audit**: the `requested` record was written.
8. **Eval only**: the operator clicked **Run** in that window within 60 s.

**Setters refuse agents.** These refuse a token carrying the agent principal: the toggle and URL list
(`UpdateConfig`, any part of the `app_debug_tools` section), grant and revoke, window attach, and
audit listing.

## Threat model

**Assets**: the operator's signed-in dashboard (access and refresh tokens and vault unlock key in
`localStorage`; every RPC the operator may call); other sessions' content visible in the UI; other OS
users' windows on a shared daemon.

**Actors**:

- A0, the operator.
- A1, a granted agent behaving normally.
- A2, an agent steered by injected content (repo files, issue text, page content it reads).
- A3, an agent of a **non-eligible or non-granted** session.
- A4, another OS user's agent on a multi-user daemon.
- A5, an unsandboxed agent with arbitrary shell as the operator's OS user.
- A6, a hostile web origin.

| # | Threat | Actor | Mitigation | Residual |
|---|---|---|---|---|
| T1 | A session of another project gets the tools | A3 | Grant pins the project at grant time. Eligibility is re-checked per call. Offered and executed are one decision in the daemon. `.session.yaml` is never read for the project | — |
| T2 | An agent turns on its own access (toggle, URL list, grant) with its agent token | A2, A3 | Every setter refuses the agent principal. The switch exists only in the operator's UI | A5, see T12 |
| T3 | Agent of session A uses session B's grant | A3 | `claims.session_id` must equal the request's session, or the sandbox IPC connection's attested session | — |
| T4 | Make another project eligible by editing its `git_url` (UpdateProject accepts agent tokens today) | A3 | Eligibility alone grants nothing: a per-session operator grant is still needed. The audit names the `git_url` used | The toggle could become *visible* on a daemon with no real tddy-coder project. Recorded as a TODO: UpdateProject/CreateProject should refuse the agent principal |
| T5 | Reaching another user's windows | A4 | Requests go only to windows of the session's OS user; listing is filtered the same way | — |
| T6 | Peer daemon, LiveKit tab or forwarded call | A3, A4 | LiveKit tabs cannot attach; peer-forwarded app-debug calls are refused | — |
| T7 | **Eval exfiltrates tokens or acts as the operator** | A2 | Per-call approval in the window, showing the full script with an explicit warning. Deny is the default and timeout means deny. Full script in the audit | **High.** Approving an eval grants the operator's authority for that script. The modal says so |
| T8 | Clickjacking the Run button | A6 | Approval renders only in a top-level window. The served page carries `frame-ancestors 'none'` + `X-Frame-Options: DENY`. The Tauri CSP already has `frame-ancestors 'none'` | — |
| T9 | Secrets leak through logs, state or DOM into the agent's transcript | A1, A2 | Captured lines redact daemon token shapes (`v2.…`) and `Bearer …`. State readers are an allow-list that excludes token and vault stores. DOM redacts password values and `data-debug-redact` | An app log line that prints a secret in another shape |
| T10 | Page content steers the agent (prompt injection via DOM text or logs) | A2 | Returned as data in a tool result, never as instructions. Sizes capped | Inherent to reading untrusted text |
| T11 | Flood: requests or stacked eval prompts | A2 | Per-session rate limit, bounded pending queue per window, one pending eval per window, every request has a deadline | — |
| T12 | **Unsandboxed agent as the operator's OS user** mints a user token via the local peer-trust socket, edits the daemon YAML or audit (desktop: all under `~/.tddy`); grants are in memory, so no file grants anything, or attaches a fake window | A5 | Guard-rail only (D1): every step it takes is outside the tools and leaves an audit record where the store is daemon-owned (supervised daemon: not writable by the session's user). A fake window it attaches only answers its own requests. It cannot click Run in the operator's real window | **Not a boundary.** Same-uid code can already drive the operator's browser profile. Documented; sandboxed sessions are the boundary |
| T13 | Stale access after the toggle goes off or a session ends | A1 | Off closes every attach stream and fails pending requests; grants die with the session and with any daemon restart (in memory only); the page stops capturing and clears its buffer on detach | — |
| T14 | The audit trail is lost or forged | A2, A5 | Write-ahead, and refuse on write failure. The directory is daemon-owned | Same-uid on desktop (T12) |

## Fail-closed behaviour

Every one of these refuses the call. The error names the reason, and the reason is audited:

- config unreadable
- audit write failure
- window gone or detached
- no answer within 10 s (60 s for eval approval)
- capability missing in the window
- peer-forwarded call
- window not attached directly to this daemon
- project deleted or no longer matching
- toggle effectively off
- caller not bound to the session

No condition falls back to a weaker check.

## Open technical debt this feature records

- **The daemon's per-RPC resolver ignores the token's signed principal**
  (`tddy-daemon-auth/src/auth/entry_parts.rs`), so an agent token acts as the operator on every
  other RPC. The app debug tools read the principal themselves, in `tddy-app-debug`'s caller
  resolver; every other RPC still needs the fix.
- **`UpdateProject` / `CreateProject` accept agent tokens and unverified `git_url`s**, which feeds
  the spoofing threat the eligibility check reads (T4). Neither should accept the agent principal;
  eligibility alone grants nothing, but the surface should not be editable by an agent at all.

## Streak layout

The feature is built as five stacked PRs (`#app-debug`), one slice each:

1. `windows` (#1160): eligibility, toggle and list, grants, attach, `AppDebugListWindows`, audit.
2. `logs`: request/answer path, capture, logs and mask tools.
3. `eval-browser`: approval and browser eval.
4. `inspect`: state readers and DOM/CSS query.
5. `eval-desktop`: native webview eval.

## References

- [Daemon settings](../daemon/daemon-settings.md) · [Session auth](../daemon/session-auth.md) ·
  [Project concept](../daemon/project-concept.md) · [Session drawer](../web/session-drawer.md) ·
  [Tddy Desktop](../desktop/tddy-desktop-tauri.md) · [Local web dev](../web/local-web-dev.md) ·
  [Managed codebase subagents](managed-codebase-subagents.md)
- Package docs: [`tddy-app-debug`](../../../packages/tddy-app-debug/docs/architecture.md) (the gate
  and everything it reads) · [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/docs/architecture.md)
  (the exec-tool seam) · [`tddy-daemon`](../../../packages/tddy-daemon/docs/daemon-endpoint.md)
  (wiring and settings) · [`tddy-tool-engine`](../../../packages/tddy-tool-engine/README.md#app-debug-tools)
  (the family module)
- Precedent for daemon→page requests: `HostService.StreamHostPrompts` / `AnswerHostPrompt`
  (`packages/tddy-host-service/src/host_prompts.rs`)
