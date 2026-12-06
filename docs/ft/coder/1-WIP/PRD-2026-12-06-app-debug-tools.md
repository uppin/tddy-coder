# App debug tools — reach the running dashboard from a tddy-coder session — PRD

**Date**: 2026-12-06
**PRD Type**: Enhancement (new capability)
**Work item**: n60
**Status**: WIP — planning only

## Affected Features

- **Primary**: [Managed codebase subagents / session tools](../managed-codebase-subagents.md) — a new
  session-tool family, `AppDebug*`, offered by the daemon under a gate no other family has.
- [Daemon settings](../../daemon/daemon-settings.md) — a **Debug tools** section: master toggle and a
  list of git URLs, rendered only when this daemon hosts a matching project.
- [Session drawer](../../web/session-drawer.md) — a per-session **Debug tools** switch on session rows
  under an eligible project; the Inspector **Tools** tab shows the new calls like any other.
- [Project concept](../../daemon/project-concept.md) — a project is *eligible* when its `git_url`
  matches the list; no new project field.
- [Tddy Desktop (Tauri)](../../desktop/tddy-desktop-tauri.md) — the webview is a debug target; eval
  runs through the native webview, not the page (the release CSP keeps `script-src 'self'`).
- [Session auth](../../daemon/session-auth.md) — new RPCs that refuse an **agent-principal** token, the
  first ones outside token renewal to do so.
- [Local web dev](../../web/local-web-dev.md) — the existing browser `debug:` mask becomes readable and
  settable per window by a tool.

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
agent cannot see the one thing it is changing. The dashboard already has a `debug`-package log mask
(`tddy:term:*`, `tddy:rpc:*`, …) that only DevTools can change, and nothing captures its output.

The capability is dangerous: a script evaluated in the dashboard runs with the operator's sign-in —
it can read the access and refresh tokens and the vault unlock key in `localStorage` and call every
RPC as the operator. Discovery also found that today **an agent token authenticates as the operator
on every RPC** (the resolver ignores the signed `principal`), that `git_url` is free text an agent
token can edit, and that an unsandboxed agent runs as the operator's OS user. The design therefore
puts every decision in the daemon, takes no identity from anything an agent can write through the
daemon, and is explicit about what it cannot defend against.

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

## Proposed Changes

### What's changing

#### 1. Eligibility — which projects count as tddy-coder

- The daemon config gains `app_debug_tools.project_urls`, **seeded** with
  `github.com/uppin/tddy-coder` and `github.com/wix-private/tddy-coder` when the key is absent.
- URLs are compared **normalised**: scheme (`https://`, `ssh://`, `git@host:`), user, trailing `.git`
  and trailing `/` dropped, host lower-cased — so `git@github.com:uppin/tddy-coder.git` and
  `https://github.com/uppin/tddy-coder` are one entry.
- A project is **eligible** when it is a **local** project of this daemon (a row in one of this
  daemon's users' registries — never a peer's row from `ListProjects` fan-out), not soft-deleted, and
  its normalised `git_url` is in the list.
- The daemon is **eligible** when at least one project is.

#### 2. The Settings section (D3, D6)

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

#### 3. The per-session switch (D1, D4)

- Under an eligible project in the drawer's project list, each **ordinary** session row (not a
  project-home or orchestrator session) carries a **Debug tools** switch, off by default, visible
  only while the toggle is effectively on.
- Switching it on records a **grant**: session id, the project id **as the daemon sees it at grant
  time**, the operator's login, the time. Grants live **only in the daemon's memory**: never on
  disk, never in the session directory or `.session.yaml` (D8).
- Switching off revokes at once. A grant dies with its session (deleted or ended), is void while
  its project is not eligible, and **does not survive a daemon restart**: after any restart every
  switch reads off and the operator switches sessions on again. Grant and revoke are audited.

#### 4. The tools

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

#### 5. The windows (scoping to the operator's own)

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

#### 6. Eval approval (D2)

- The target window shows a modal with the full script, the session name and id, the project and the
  requesting principal, and a warning that the script runs with the operator's sign-in. The buttons
  are **Run** and **Deny**, and **Deny** is focused.
- If there is no answer in 60 s the request is **denied**. Only one eval may wait per window; a second
  is refused ("an eval is already awaiting approval").
- The approval only renders in a **top-level** window: a framed dashboard auto-denies. The daemon's
  served page gains `frame-ancestors 'none'` / `X-Frame-Options: DENY`.
- **Browser tab**: the approved script runs in the page as an async function, and its settled value
  is answered. **Desktop**: the release CSP stays unchanged. The approved script runs through the
  native webview's evaluation, which the page CSP does not govern. The native evaluation only starts
  the script and hands its promise to the page's debug agent under the daemon-minted request id. The
  agent answers with the settled value over the same answer path every other request uses, so
  awaited results come back on both targets (D10).

#### 7. Audit trail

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

#### 8. Capability matrix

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

### What's staying the same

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
| T8 | Clickjacking the Run button | A6 | Approval renders only in a top-level window. The served page gets `frame-ancestors 'none'` + `X-Frame-Options: DENY`. The Tauri CSP already has `frame-ancestors 'none'` | — |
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

## Impact Analysis

### Technical impact

- **Protos:** a new `AppDebugService` (window attach stream, answer, grant, list grants, list audit).
  `DaemonSettings` and `GetConfigResponse` gain the `app_debug_tools` section and eligibility.
- **Daemon:** a new library crate owns the gate, eligibility, grants, the window registry, the
  request/answer pump and the audit. The daemon only wires it (`tddy-daemon` is wiring-only).
- **Tool engine / daemon RPC:** a new tool family, offered through the existing offered-catalog hook
  and dispatched through the existing family chain.
- **Web:**
  - a page-side debug agent (attach, capture, mask, state readers, DOM query, eval, approval modal,
    banner);
  - the Settings section;
  - the drawer switch.
- **Desktop:** the native-evaluation port, handed to the hosted daemon at startup.
- **Dependencies:** none new. `sha2` is already in the workspace. Tauri 2.12's
  `WebviewWindow::eval_with_callback` is already in the locked version.

### User impact

The operator sees nothing until a project matches the list. After that:
- the operator opts in at three levels: the toggle, the session switch, and per-eval Run;
- every attached window shows that it is attached;
- the audit is visible in Settings.

## Implementation Plan

A streak of five stacked PRs (`#app-debug`), in the changeset's decomposition:

1. `windows`: eligibility, toggle and list, grants, attach, `AppDebugListWindows`, audit.
2. `logs`: request/answer path, capture, logs and mask tools.
3. `eval-browser`: approval and browser eval.
4. `inspect`: state readers and DOM/CSS query.
5. `eval-desktop`: native webview eval.

## Acceptance Criteria

- [ ] With no project matching the list, Settings renders no **Debug tools** section. `UpdateConfig`
      setting `enabled: true` is refused with `failed_precondition` and the file is unchanged. A stored
      `enabled: true` reads back as effectively off.
- [ ] With a matching project, the section renders. Toggling it on shows the seeded URL list. Edits
      persist. Toggling off hides the list and keeps it in the file.
- [ ] `UpdateConfig` touching `app_debug_tools`, the grant RPCs and window attach refuse an
      agent-principal token with `permission_denied`.
- [ ] A session of an eligible project is offered no `AppDebug*` tool until the operator switches it
      on in the drawer. Switching it off removes the tools from the next listing and refuses the next
      call.
- [ ] A session whose `.session.yaml` claims an eligible project, but which has no grant, is refused.
      A grant for session A does not serve a call bound to session B.
- [ ] `AppDebugListWindows` lists only windows of the session's OS user that attached directly. A
      LiveKit-reached tab and a peer-forwarded call are refused.
- [ ] `AppDebugReadLogs` returns a `tddy:*` debug line logged in the window after attach, with a
      daemon token in it redacted. `AppDebugSetLogLevel` changes the window's mask until reload.
- [ ] `AppDebugReadState` reads a registered reader. `AppDebugQueryDom` returns matched elements with
      the requested computed styles and redacts a password input's value.
- [ ] `AppDebugEval` runs only after **Run** in the target window. **Deny** and a 60 s timeout are
      refusals. A framed dashboard auto-denies. In the desktop the release CSP is unchanged and the
      eval still returns its result.
- [ ] Every call, refusal, toggle change, list edit, grant and revoke appears in the daemon-owned audit
      with actor and outcome. If the write-ahead record cannot be written, the call is refused.
- [ ] After a daemon restart no session holds a grant: every drawer switch reads off and no
      session is offered an `AppDebug*` tool until the operator switches it on again.
- [ ] An approved `AppDebugEval` whose script `await`s returns the settled value (and a rejection as
      an error) in **both** a browser tab and the desktop.
- [ ] Turning the toggle off detaches every window, fails pending requests and removes the tools from
      every session.

## References

- Changeset: [`docs/dev/1-WIP/2026-12-06-app-debug-tools.md`](../../../dev/1-WIP/2026-12-06-app-debug-tools.md)
- Precedent for daemon→page requests: `HostService.StreamHostPrompts` / `AnswerHostPrompt`
  (`packages/tddy-host-service/src/host_prompts.rs`)
