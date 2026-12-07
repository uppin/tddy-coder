# Daemon settings — design

## Purpose

The daemon's own configuration, readable and writable from its UI. Before this, changing a LiveKit
URL meant editing YAML and restarting; the desktop app is *a daemon with a UI*, so its settings
belong in that UI.

The **YAML file the daemon was started with stays the source of truth.** Nothing here introduces a
second store.

## The service

`daemon_config.DaemonConfigService` — `packages/tddy-service/proto/daemon_config.proto`, implemented
in `packages/tddy-daemon/src/daemon_config_service.rs`, with the rules themselves as pure functions
in `daemon_settings.rs`.

| Method | Gated | Behaviour |
|---|---|---|
| `GetConfig` | yes | the effective configuration, **secrets redacted** — an API secret is reported as *set*, never returned — plus the path of the file an update writes |
| `UpdateConfig` | yes | validate → write that file → apply what can be applied live → name what cannot |
| `GetClientConfig` | **no** | the payload a browser gets unauthenticated at `GET /api/config` |
| `GetIntegrationStatus` | yes | the live state of each optional integration the daemon has wired — see [Integration status](#integration-status) |

**The gate is a mapped login, not just a verified token.** Every gated method admits a caller only
when their session token verifies **and** its login is mapped in the daemon's `users.yaml` — the same
rule every other gated RPC resolves an OS user by, read live so a supervisor reload applies. A valid
token for a login no row maps is refused, naming `users.yaml`; there is no default OS user and no
fallback. This is what keeps a login any peer vouches for from reading or rewriting a daemon's
configuration — its LiveKit secret included — or minting room JWTs through it.

`GetClientConfig` is deliberately ungated: it is read *before* sign-in, because it is what tells a
page there is a daemon to sign in to. It carries a LiveKit URL and room name, the agent allowlist,
the debug mask, the instance id and `auth_flow` — which GitHub sign-in this daemon serves
(`"redirect"`, `"device"`, or absent for none; see [session-auth.md](session-auth.md#minting-login))
— and no secrets. A gate there makes a desktop webview unable to
bootstrap at all.

## Integration status

An optional integration — LiveKit, Telegram and GitHub sign-in — has one answer to "is it configured,
is it up", and `GetIntegrationStatus` returns it: a list with one entry per wired integration, ordered
by id, each with its label, its state and when it entered that state. The call is gated like
`GetConfig`, and is served by the daemon itself rather than by the integration, so it stays readable
when the integration is the thing that is down.

| State | Means |
|---|---|
| `Disabled` | Switched off, or not configured at all. |
| `Misconfigured` | Configured with a required field missing; the entry names the missing fields (for LiveKit, any of `url`, `api_key`, `api_secret`; for Telegram, `bot_token`). |
| `Connecting` | Configured completely; nothing has answered yet. |
| `Connected` | The integration is up: LiveKit's common room is joined, or a session room has been opened; Telegram's bot was recognised, or a message was delivered. |
| `Unreachable` | Configured and not answering; the entry carries the last failure. |

LiveKit reports from two places: the common-room connection (connecting, joined, failed or lost,
with retries keeping the moment the outage began) and every session-room open. A room that could not
be opened because the LiveKit **server** could not be reached makes the entry `Unreachable`; a room
that failed for a reason that is the session's own — its checkout is gone, its terminal could not be
exposed — leaves the entry alone. A daemon with no LiveKit configured reports `Disabled`, never an
error. A **local session attach does not depend on any of this**: it never waits on, or fails with,
an unreachable LiveKit; the failure appears here instead ([Session rooms](session-room.md)).

Telegram reports as `telegram`, labelled **Telegram**:

| Config / event | State |
|---|---|
| no `telegram:` block, or `enabled: false` | `Disabled` |
| `enabled: true` with an empty `bot_token` | `Misconfigured` — missing `bot_token`; the daemon starts no bot |
| the bot is starting and its token has not been checked yet | `Connecting` |
| the bot's identity check succeeded, or a send succeeded | `Connected` |
| the identity check failed, or a send failed | `Unreachable` — the last error |

The daemon checks the bot's identity with Telegram before it starts listening for chat messages, so
a revoked token shows as `Unreachable` before any message is due. **No reported Telegram error
contains the bot token**: Telegram's API addresses embed it, and it is replaced with `<bot-token>`
before the error is recorded. The `telegram:` block gains no field for any of this.

GitHub sign-in reports as `github`, labelled **GitHub sign-in**, from the `github:` block alone —
read once at wiring, since the block is what turns the surface on:

| Config | State |
|---|---|
| no `github:` block | `Disabled` — no sign-in is served; the daemon still holds its signing key and serves its session services |
| a block naming a provider (`stub: true`, or a `client_id`) | `Connected` — the provider is registered, which is all the wiring can know at startup |
| a block naming neither | `Misconfigured` — missing `github.client_id`; the daemon starts no auth service for it, and the vaults stay unopened |

### On the settings screen

The LiveKit block of the settings screen shows the `livekit` entry as one line: **Off**,
**Missing: url, api_secret**, **Connecting…**, **Connected · 3m** or **Unreachable · 12s: <error>**,
the duration being how long the integration has been in that state. A **Telegram** block below it
shows the `telegram` entry the same way (**Off**, **Missing: bot_token**, **Connecting…**,
**Connected · 3m**, **Unreachable · 12s: <error>**); Telegram is configured in the YAML file, so the
block has no fields. A daemon that reports no `telegram` entry shows no Telegram block. The screen
reads the status when it opens, every 5 seconds while it stays open, and right after a successful save, so an operator who
saves a URL sees whether the daemon reached it. A daemon that answers `Unimplemented` (an older one)
gets no line and is not asked again; any other failed read shows **Status unavailable: <message>**
on the LiveKit line, drops the Telegram block (whether the daemon has a Telegram entry is then
unknown), and never lands in the save error. Implementation:
[daemon-settings-screen.md](../../../packages/tddy-workspace-web/docs/daemon-settings-screen.md).

## What an update means

An update carries the **complete** settings message; a partial one would be indistinguishable from a
request to clear the fields it omits. From that:

- **Secrets**: an omitted `api_secret` leaves the stored one alone — the UI never held it to send
  back. A supplied one replaces it. The form must therefore send *nothing* rather than `""`.
- **Validation happens before any write.** A refused update leaves the file byte-for-byte unchanged.
  A LiveKit URL must be `ws://` or `wss://`.
- **Writes are atomic** — a temp file in the same directory, then a rename, carrying the target's
  permissions — so a failed write can never truncate an operator's config.
- **What cannot be applied live is named**, not dropped: `restart_required` lists field paths such as
  `listen.web_port`. The UI shows them.
- **The user mapping is not part of it.** The written file never carries a `users:` key — the
  GitHub → OS-user mapping lives in `users.yaml` beside it, and a `users:` key there fails the
  daemon's load. `UpdateConfig` writes no `users.yaml` either: its message carries no mapping. On an
  unsupervised daemon (desktop, dev) first-login enrolment is that file's one writer; under
  `tddy-supervisor` nothing in the daemon writes it.

## The common-room switch

**`livekit.enabled` decides whether this daemon joins its common room at all**, and the settings
screen renders it as a checkbox above the LiveKit fields. It **defaults to `false`**, so the common
room is opt-in: a block carrying url, key, secret and room names a room the operator *could* join,
not one the daemon does.

Switching it off preserves everything else in the block, so switching back on is one checkbox rather
than four credentials retyped. That is the whole point — before the flag, "off" was expressible only
by deleting a working block.

It governs the **common room only**:

- **Off:** no target for the supervisor, no peer discovery assembled, no advertisement published,
  and no common-room token minted by either mint. The web app constructs no `Room` and mints no
  token; the host directory reports the LiveKit source as `idle`, never `error`.
- **Still on either way:** authentication. A daemon signs session tokens with its own Ed25519 key,
  not with anything in the `livekit:` block, so a daemon with the common room off — or with no
  `livekit:` block at all — still authenticates its own gated RPCs, including `DaemonConfigService`,
  the one an operator switches it back on from. Per-session rooms, screen sharing and the
  `#/livekit` rooms panel read the same block for their own purposes and are not governed by the
  flag.

## The app debug tools section

**`app_debug_tools.enabled` switches the session debug tools on**, and the settings screen renders
the section only when this daemon hosts a project whose normalised `git_url` is in the section's
`project_urls` — the canonical remotes of this repository are seeded the first time the key is read,
and the list survives the switch going off. A stored `enabled: true` with no matching project reads
back as stored on, effective off.

The screen shows the effective state, the URL list (editable while on, still sent while off, so
switching back on needs no retyping) and the eligible projects the daemon computed. The same view
lists the latest entries of the daemon-owned audit trail the tools write ahead to — who, what, which
window and the outcome — read through `ListAuditEntries` and re-read after every save.

Only the operator may change the section: an update from a token carrying the agent principal is
refused `permission_denied`, and so is turning the tools on while no project matches
(`failed_precondition`) — every refusal before the config file is touched, and every one audited.
The gate the tools enforce, the per-session grant and the attached windows are described in
[app-debug-tools](../coder/app-debug-tools.md).

## Prometheus metrics

```yaml
metrics:
  listen: "127.0.0.1:9464"   # absent ⇒ no metrics listener at all
```

`GET http://<listen>/metrics` serves the OpenMetrics text exposition (`text/plain; version=0.0.4`);
every other path on that listener 404s, and the web listener serves no `/metrics`. There is no
auth on the listener — the private bind is the control, so bind loopback or a firewalled interface.

A `metrics.listen` whose port equals `listen.web_port` refuses startup, naming both settings.
The section applies at startup only: changing it needs a restart. Settings saves leave it
untouched — an update patches only the LiveKit and `listen` fields it renders, carrying the rest
of the file (this section included) through unchanged.

Initial families: `tddy_build_info{version}`, `process_open_fds` (sampled at scrape time),
`tddy_sessions_active{kind}`, `tddy_session_starts_total{result}` (`started` / `failed`),
`tddy_rpc_requests_total{service,method,code,listener}`,
`tddy_rpc_request_duration_seconds{service,method,code,listener}` (histogram),
`tddy_livekit_rooms_connected`, `tddy_livekit_reconnects_total{room,phase}`
(`reconnecting` / `reconnected` / `disconnected`), `tddy_livekit_joins_total{room,result}`
(`joined` / `failed`), `tddy_livekit_publish_failures_total{topic}` and
`tddy_livekit_set_metadata_timeouts_total{room}`. `room` is the room **kind** — `common`,
`session`, `terminal` — never a room name, so the label set stays bounded however many sessions
come and go.

Every RPC the daemon answers is counted with the serving path it arrived on, as the `listener`
label: the web listener (`web`), Tddy Desktop's in-process service (`desktop`), the common room's
RPC participant (`livekit`), the local Unix socket (`local`) and the agent-tool sockets (`agent`).
The counters travel with whichever registry the runtime built, and the runtime builds one whenever
`metrics_store` is on even with no `metrics:` listener — so a daemon that only records its history
still records its RPC rates and LiveKit churn, and the Prometheus listener, when there is one,
serves the same numbers.

The LiveKit families are fed where the events happen: the common room's discovery loop counts the
reconnect phases it is told about, its join attempts and the `set_metadata` rounds that overrun
their budget; the RPC participant counts its joins; the session rooms count failed data publishes
by topic and hold the open-room count for as long as they host.

Bounded resources register a named limit with `tddy_limits::LimitRegistry` (production code uses
`LimitRegistry::process()`; tests use their own `LimitRegistry::new()`). When a registry is
attached with `DaemonMetrics::with_limits`, each live limit is served at scrape time as five
families labelled `limit` and `kind` (plus the limit's own labels): `tddy_limit_capacity`
(absent for a limit with no capacity), `tddy_limit_depth`, `tddy_limit_high_water`,
`tddy_limit_rejected_total` and `tddy_limit_dropped_total`. Dropping the last clone of a limit's
handle removes it from the exposition. The QueryBranch blocking lane registers
`work_queue.query_branch_lane` (`Pool`, capacity 4): permits in use as depth, each refusal as a
rejection.

## Resource history (`metrics_store:`)

```yaml
metrics_store:
  enabled: true            # default; false records nothing
  sample_interval_secs: 60 # default; at least 10
  retention_days: 7        # default; at least 1
  session_processes: true  # default; false walks no session process tree
```

Independent of `metrics:`: every daemon, Tddy Desktop's embedded one included, samples itself
into one SQLite file per UTC day under `<tddy data dir>/metrics/` (`YYYY-MM-DD.sqlite`) unless
turned off. Each tick records the process (resident memory, open descriptors, threads, CPU
time), task counts by state, the data directory's filesystem and the metrics directory's own
size, every registered limit, and the daemon's own counters: RPC calls per service, method, code
and listener, the LiveKit reconnect phases, joins, publish failures and `set_metadata` timeouts,
rooms connected, session starts and active sessions — the same numbers a `metrics:` listener
would scrape. Day files older than the retention are deleted whole. An
interval below 10 s or a retention of 0 refuses to load, naming the field. Like `metrics:`, the
section applies at startup only.

With `session_processes: true` (the default), each tick also records, **per live local session**,
the memory and CPU of the processes that session runs — the agent and everything it started:
shells, builds, tests, language servers. All are labelled `session=<session id>` and
`source=walk`:

| Series | Kind | Unit | Meaning |
|---|---|---|---|
| `session_memory_footprint_bytes` | gauge | bytes | **The primary memory signal.** macOS: Σ `ri_phys_footprint` (resident + compressed + swapped dirty memory — Activity Monitor's figure). Linux: Σ (`RssAnon` + `VmSwap`) |
| `session_rss_bytes` | gauge | bytes | Σ resident set size |
| `session_cpu_seconds_total` | counter | seconds | Σ (user + system) of the live processes, plus the time of the children they have already reaped |
| `session_process_count` | gauge | count | processes in the tree |
| `session_process_footprint_bytes` | gauge | bytes | the 5 largest processes by footprint, each labelled additionally `pid`, `ppid`, `command` |
| `session_process_rss_bytes` | gauge | bytes | the same 5 processes' resident size, same labels |

A session's roots are its agent plus its own shell terminals: a PTY-run agent's main process; a
tmux-run agent's **pane** process — read from the session's `.session.yaml` `pid` and accepted
only when its start time equals the pane start `tabs.yaml` recorded at launch, so a reused pid is
never trusted (the main handle of a tmux-run session is only the tmux client); a tool session's
process-tab pid; a sandboxed session's runner pid; and every `bash` terminal of the session.
Sessions whose agent runs on another machine (a `target:` session) are not sampled — the local
process is only the transport client. The whole descendant tree is walked from the roots: on macOS
with `proc_listchildpids` per level, on Linux with one scan of `/proc` per tick.

A session whose root has exited, or whose tree cannot be read, records nothing that tick and is
logged; the other sessions and the daemon's own series are unaffected. A process that exits
between being listed and being read is simply no longer in the tree. Known limit: a process that
double-forks out of the tree (a build-server daemon) is not counted — a session's cgroup scope
would see it, and making the scope the metrics root is the follow-up recorded on
`docs/dev/todo/2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md`.

With `session_processes: false` the sampler walks no process tree and asks the session host for
no roots; no `session_*` series is recorded and the daemon's own series are unaffected.

### Reading the history — the orchestrator's metrics tools

An orchestrator (project-home) session reads the recorded history through two exec tools, without
shell access to the host:

- `ListMetricSeries { from?, to?, prefix? }` answers the series recorded in the range — each with
  its labels, kind (`gauge` or `counter`), unit, and first and last sample time. The range defaults
  to the last 24 hours; `prefix` narrows by name. Times are RFC 3339 or relative (`-30m`, `-2h`,
  `-1d`).
- `QueryMetric { series, labels?, from, to?, step_secs?, aggregate? }` answers one series' points,
  oldest first, at most 1,000 (the answer says `truncated` when it capped — widen `step_secs`).
  With `step_secs` the points are folded per step by `aggregate`: `avg` (default), `min`, `max`,
  `last`, or `rate` (the per-second increase; counters only). A query for a series the store does
  not hold in the range is refused naming it; `rate` on a gauge is refused by the store.

A host that records no metrics (`metrics_store.enabled: false`) refuses both tools, naming why.
The answers come from the same store the sampler writes, so a tool answer and the Prometheus or
day-file views of the same instant agree. See
[Project concept § Project-home tools](project-concept.md#project-home-tools) for the
table rows.

## Runtime reconfiguration

Only the LiveKit block applies live. A supervisor owns the running common-room connection and, when
the switch, the URL or the room name changes, **tears the current one down before bringing the new
one up**. Saving the toggle therefore disconnects a live room, and re-enabling rejoins it — neither
needs a restart.

The failure mode is deliberate: a block missing any of the four fields it needs to be joinable never
becomes a target, so the daemon ends up **disconnected**, with a warning naming what was missing —
never silently still in the old room while the settings screen reports the new one. A daemon that was
*told* not to join is logged differently, at info rather than warning: an operator who switched
LiveKit off has not misconfigured anything, and the two must not read alike.

## Retired keys

A config may still carry a key the daemon no longer acts on. It loads, the value is ignored, and the
daemon logs one warning per such key at startup.

- `project_home.idle_stop_secs` — a project's main is no longer stopped for idleness. Stopping an idle
  session is an automation ([Project concept § Session idle and active events](project-concept.md#session-idle-and-active-events)).
  An empty `project_home:` section is accepted silently.

## Known limits

- **Comments are lost.** Writing re-serializes the config, so an operator's YAML comments do not
  survive a save. Field values do — verified by round-tripping `dev.daemon.yaml`, `dev.desktop.yaml`
  and `config.example.yaml`. Preserving comments needs a comment-aware YAML editor. A save and a
  desktop first-login enrolment (which writes `users.yaml`, not this file) are serialised against each
  other, so their writes never interleave.
- **Peer discovery does not follow a runtime reconnect.** A daemon that *gains* a common room at
  runtime serves its roster there but does not discover the other daemons in it until restarted.
- **The UI edits the LiveKit block only.** Everything else is read-only and reported as
  restart-required.

## Related docs

- [Tddy desktop app (Tauri)](../desktop/tddy-desktop-tauri.md)
