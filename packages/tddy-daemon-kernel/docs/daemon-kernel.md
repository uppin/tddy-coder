# Daemon kernel (tddy-daemon-kernel)

The symbols every `tddy-daemon` subsystem reaches into `connection_service` for, in a crate a
subsystem can depend on without depending on the daemon.

The crate's own rustdoc (`src/lib.rs`) is the reference: what is here, who reached for it, and the
de-duplication each symbol went through. This page is the **admission rule** — what belongs in the
kernel and what does not — because that is the question every later `#unbundle` node asks.

The kernel's **interface** is its `:api` target (`packages/tddy-daemon-kernel/api/`), a Bazel-only
crate with no manifest of its own that the kernel re-exports in full. `#flat-api` put the first
interface values there; since `#flat-ports` p16 (#1488) the **peer-forwarding surface** lives there
too — `daemon_identity` (the daemon's two ids), `peer_forwarding` (`CommonRoom`, the routing
vocabulary, the two `PEER_FORWARD_*` deadlines), `stream_relay` and `peer_calls` (the typed forwards
and the `PeerCalls` port) — because the subsystems that route a call to a peer
(`tddy-daemon-livekit`, `tddy-host-service`, `tddy-session-files`) hold the api, not this
implementation. The kernel re-exports every name, so a caller's path is unchanged; the api's own
unit tests run through the part's `api-unit` target.

## Why a crate and not a wider visibility

**`pub(crate)` does not cross a crate boundary.** A module split is served by widening a field; a
crate split is not served by it at all. Once the consumer is a different crate the shared surface has
to be a crate of its own, which is what makes a subsystem move mechanical rather than impossible.

## What belongs here

| Admitted | Rule |
|---|---|
| A **symbol** several subsystems reach for | the default. The unit is the transitive call closure, measured before the move — `spawn_as_user` is 179 of `spawner.rs`'s 2,539 lines; `privilege_drop` 63 of 400; `user_paths` 34 of 210 |
| A symbol that exists **more than once** | consolidating it is a behaviour decision made once, here, and stated. `now_unix_ms` saturates because the alternatives were an `i64` refusal and a bare `as u64` cast that truncates |
| A **port** a subsystem is injected through | when a service would otherwise name a concrete type from a crate that depends on it. The trait goes here, the implementation stays with the subsystem, and the composition root in `tddy-daemon` injects it — see [Ports](#ports) |

Every origin module re-exports every lifted name, so no caller in `tddy-daemon` changes and there
stays exactly one definition of each.

## What does not

- **A subsystem.** The model registry, telegram, screen sharing, sandbox, spawn, auth and LiveKit are
  services in their own right and belong to their own crates.
- **A module, as a rule.** `config` was the first exception, and a deliberate one: four moving
  modules and every handler in both new services take `&DaemonConfig` and read disjoint parts of it,
  so there is no smaller cut at the crate level — the symbol *is* the module. Inside the crate it is a
  module directory (see [`config` layout](#config-layout)). The alternative, a narrow value struct per
  consuming crate, is authoring rather than moving, and every later node would repeat it. Since
  `#flat-ports` p2 (#1472) the config **values** live one step further out, in the
  `tddy-daemon-kernel-config` library part (`packages/tddy-daemon-kernel/config/`), so a crate that
  only reads a config section depends on the library and not on the kernel; the environment reads and
  the config-to-crate mappings stayed in this crate, and `config` re-exports the library. The other
  two are whole leaf modules with no session-host state, which the host and the RPC families above
  it both reach, and which no subsystem crate owns: `relay_idle` (`RpcActivity`, the handle every RPC
  handler bumps so a relay daemon does not shut down mid-session, over
  `tddy_task_idle::IdleTimeoutTracker`)
  and `local_token_tonic_adapter` (`LocalTokenUdsTonicAdapter`, which serves `MintLocalToken` from the
  Unix socket's peer credential). They are why this crate depends on `tddy-task-idle`, `tddy-github`
  and `tonic`, and `tddy-session-lifecycle` re-exports both under their old paths.
- **Anything the moving families do not reach.** `pty_registry.rs` was moved here and then retracted
  untouched on exactly that test.
- **The daemon's signing key and key directory.** They are auth's (`tddy-daemon-auth`), and they
  must not land here even if several crates reach them.
- **The participant-identity rule.** `SPLIT_AGENT_IDENTITY_PREFIX` and the other non-daemon
  prefixes are defined in `tddy_service::participant_identity`, beside
  `may_be_daemon_discovery_identity`, because the kernel depends on `tddy-service` and the rule must
  be one both the mint and discovery read. `daemon_identity` re-exports the split-agent prefix for
  the crates that mint agents' identities.

## Ports

The operator-channel port, the notification values and the two feed ports are defined in the `:api`;
the kernel re-exports `operator_channel` and `session_notification` under the paths below.

### `agent_activity` and `conversation_frames` — the live feeds

`AgentActivitySink` (`publish`) is all a publisher needs: the jail bridge holds it.
`AgentActivity` extends it with what the handlers that stream and record a session's activity call,
and `ToolTurnPairs` pairs the tool calls a session's hooks and transcript both report.
`ConversationFrameFeed` is the subscribe and publish of a subagent conversation's frames. The
broadcast channels and their state stay in the kernel: `AgentActivityHub`, `ToolTurns` and
`ConversationFrames` implement the ports. The host (`tddy-session-lifecycle`) injects them, and
`user_paths::OsUserDirs`, into `tddy-session-activity`.

### `operator_channel::OperatorChannel`

```rust
#[async_trait]
pub trait OperatorChannel: Send + Sync {
    fn id(&self) -> &'static str;
    fn follows_presenter_events(&self) -> bool { true }
    async fn on_presenter_event(&self, session_id: &str, event: &ServerMessage)
        -> anyhow::Result<()>;
    fn wants_notification(&self, notification: &SessionNotification) -> bool;
    async fn on_notification(&self, notification: &SessionNotification) -> anyhow::Result<()>;
}
pub type SharedOperatorChannel = Arc<dyn OperatorChannel>;
pub struct NoOperatorChannel;
pub fn awaits_operator(mode_changed: &ModeChanged) -> bool;
```

**A chat an operator is reached on.** A session reaches its operator two ways, and both end at this
one port:

| Path | Methods | Fed by |
|---|---|---|
| **Presenter events** — a workflow session's presenter stream, in stream order (elicitations, state lines) | `on_presenter_event` | `tddy-session-activity`'s `presenter_observer_task`, for each event of the child's `PresenterObserver` stream |
| **Notifications** — the attention-worthy events off the session-notification bus | `wants_notification`, then `on_notification` | `tddy_session_activity::session_notifications::OperatorChannelSubscriber`, the bus adapter that registers a channel as a subscriber named after `id()` |

`id()` is what the channel logs under and reports on the integration status board. An error from
`on_presenter_event` ends that session's presenter observer, as a failed stream read does; an error
from `on_notification` is logged by the bus and never reaches the RPC that published it.
`wants_notification` is asked first, so a channel that sends over a network is never handed what it
would only discard.

`tddy-session-lifecycle`'s `DaemonSessionHost` holds a `SharedOperatorChannel` (the
`operator_channel` field), and `tddy-daemon`'s `runtime/mount_host.rs` installs it twice from the
same value — on the host, and on the daemon's bus through `OperatorChannelSubscriber`. The one
implementation is `TelegramDaemonHooks` in
[`tddy-telegram-control`](../../tddy-telegram-control/docs/architecture.md), installed when a bot is
configured.

**Absence is the named null object `NoOperatorChannel`**, the extensions convention
([extension-ports.md](../../tddy-daemon-extensions/docs/extension-ports.md)). It wants no notification
and accepts every presenter event, and its `follows_presenter_events()` answers `false`. That answer
is what the observer's spawn rule reads: the observer runs when a channel follows presenter events
**or** a notification bus wants them, and is not started when neither does. The bus is what lights a
workflow session's drawer indicator in `tddy-web`, so the observer — connect with retry, stream, bus
publish — runs on every daemon, Telegram or not, and only the chat half is behind the trait.

**The core owns the presenter-gate rule.** `awaits_operator(&ModeChanged)` is the one answer to
"this mode waits on a human": document review, markdown viewer, feature input, select, multi-select
and text input do; `Running`, `Done` and a mode change naming no mode do not. The drawer indicator
turns a session's dot yellow on it, and Telegram opens and closes its per-chat elicitation queue on
it, so the two cannot disagree about a gate. It is here rather than in a channel because it must hold
on a daemon with no channel at all.

**Why the kernel and not `tddy-daemon-extensions`.** The port carries `tddy-service`'s
`ServerMessage`, and the extensions crate stays free of `tddy-service`. The integration status board
the Telegram channel reports on stays in extensions.

### `live_sessions` — which sessions the daemon holds a live agent for

`LiveSessions` (`src/live_sessions.rs`) is a snapshot of the session ids with at least one live agent
tab on this daemon — the one thing `is_active` is read from ([Session liveness](../../../docs/ft/daemon/session-liveness.md)).
It is a plain value type: `none()`, `of(ids)`, `contains(&str)`, `ids()` (every live id, in no
order) and `union(other)`. A snapshot, not a
handle, because the listing that reads it runs on the blocking pool, away from the async locks of
the holders that produce it (`CliSessionManager::live_agent_sessions`,
`SandboxSessionManager::live_sessions`).

`HeldSessions` is the port for a surface handed the daemon's processes without naming the managers:
`live_sessions()` and `stop_session(session_id)` (stop every process held for the session — its main
and its tabs). `NoHeldSessions` holds nothing (every test fixture). `LateBoundHeldSessions` answers
as `NoHeldSessions` until the host exists and the real holder is bound once (`bind`, first binding
wins) — what Telegram and the remote-git service, both built before the session host, are given.
`tddy-daemon` binds it in `install_session_host` to the host's terminal-session store.

### `user_dirs` — where a user's things live under the tddy data root

`UserDirs` (`api/user_dirs.rs`, `#flat-ports` p10) is the port for a surface that needs a user's
sessions base, projects directory or repos base without reaching into the kernel's user-path
implementation: `sessions_base_for_user`, `projects_path_for_user` and `repos_base_for_user`, each
resolved per OS user with the daemon's config dir as the single source of truth and the profile
default, then the user's home `~/.tddy`, behind it. The real resolver is the kernel's
`user_paths::OsUserDirs`, built and injected by the daemon wiring; `tddy-app-debug` and
`tddy-worktree-service` hold the port. The passwd lookup underneath (`home_dir_for_user`) lives in
the `tddy-daemon-kernel-privilege` library, beside the other account lookups.

### `session_notification` — the types the port names

`SessionNotification`, `SessionNotificationKind` (`Activity`, `AttentionRequired`),
`SessionNotificationSource` (`ActivityStatus`, `AgentToolCall`, `Presenter`, `Agent`,
`PendingQuestion`, `SessionEnded`, `BecameIdle`, `BecameActive`, …) and an agent
notification's content (`AgentNotification`, `NotificationLevel`) are defined here so the port can
name them. A `SessionEnded` notification carries `SessionNotification.ended: Option<SessionEndNotice>`
(`{ outcome, exit_code }`), so a reader branches on how the session's agent ended without parsing
the text (`#activity-wake` 1/3). `SessionNotification.activity_status: Option<String>` carries the
wire status an activity-status notification was raised for (`Done`, `WaitingForInput`, …), so the
project notification log keeps it and a session watch can tell a finished turn from a wait for input
(`#activity-wake` 2/3); it is `None` on every other notification. `BecameIdle` and `BecameActive`
carry the status that crossed the active/idle line in it. `SessionNotificationSource::reaches_the_operator`
is the one predicate the operator surfaces (the drawer stream, Telegram, Tddy Desktop,
`ReadProjectNotifications`) ask: false for a session's own sources (`is_a_sessions_own`) and for the
two transitions. The bus, its subscriber trait and its subscribers live in `tddy-session-activity`,
whose `session_notifications` module holds them —
[session-notifications.md](../../tddy-session-activity/docs/session-notifications.md).

### Tests

`tests/operator_channel_acceptance.rs` pins the gate rule over every mode that asks a question and
every autonomous one, the null object's answers (wants nothing, follows no presenter stream, accepts
every event), the trait's default for `follows_presenter_events`, and delivery through the shared
port.

`tests/telegram_extraction_shape.rs` pins the shape of the cut around the port:
`connection_service` names no Telegram symbol and holds the operator-channel port, its one consumer
goes through the port, `tddy-session-lifecycle` declares no `teloxide` and holds no `telegram_*`
module, `tddy-telegram-control` depends on `tddy-telegram` and `tddy-session-lifecycle` with no edge
back from either, and no `telegram_session_control` module exceeds 800 production lines. The suite
parses manifests with `toml` (a dev-dependency) and checks every dependency table, so a comment
naming a crate is not mistaken for a dependency on it. The workspace-wide rule — no crate but
Telegram's own and the daemon's wiring names a Telegram crate — is the ratchet in
`tddy-daemon-extensions` ([extension-ports.md](../../tddy-daemon-extensions/docs/extension-ports.md#telegram-the-operator-channel-and-its-ratchet)).

## Users, the live holder and first-login enrolment

### `users_file` — where the mapping is read from

The GitHub → OS-user mapping lives in **`users.yaml`**, never in `daemon.yaml`
(the config library's `users_file.rs`). `DaemonConfig::load_on` refuses a `users:` key on disk
before typed parsing (`refuse_users_key` in the library's `daemon_methods.rs`), with an error naming
`users.yaml`, the way it
refuses `supervisor:`; then it fills `DaemonConfig.users` from the file:

| `UsersFileSource` | When | The file | Enrolment |
|---|---|---|---|
| `HandedBySupervisor(path)` | `TDDY_USERS_FILE` (`USERS_FILE_ENV`) is set — `tddy-supervisor` names it at exec | that path; refused unless root-owned and closed to group and others | refused (`LiveUsers::owned_by_supervisor`) |
| `BesideConfig(path)` | otherwise (desktop, `--user`, dev) | `users.yaml` (`USERS_FILE_NAME`) beside the daemon's config | the first login writes it |

`UsersFileSource::resolve(config_path, handed)` decides; `from_environment` reads this process's
environment; `load_users_file_on(fs, source)` reads the rows — an empty file maps nobody, a mapping to `root`
and a login mapped to two OS users are refused. **A missing file is an error naming it, never an empty
mapping**: every installer and dev script renders one, so a daemon that finds none was not set up the
way this system renders it. `USERS_FILE_ENV`'s spelling is pinned against the supervisor's
(`tddy_supervisor_api::api::handover::USERS_FILE_ENV`) by `tddy-session-lifecycle`'s
`the_supervisor_and_the_daemon_share_one_user_socket_prefix`.

### `LiveUsers` — the rows held once per running daemon

`DaemonConfig.users` is a `LiveUsers` (the config library's `live_users.rs`), not a `Vec<UserMapping>`. It is a
cheap-to-clone handle on one `Arc`'d set of rows, so **cloning a `DaemonConfig` shares the rows
rather than copying them**. The daemon hands each of its services a clone of one loaded config, and
every one of them therefore reads the same rows: a row enrolled through any of them is seen by all of
them at once, with no restart.

The field stays deserializable, so an in-memory config built from a YAML literal in a test can still
carry `users:`; it is **never serialised** (`skip_serializing`), so no rewrite of `daemon.yaml` ever
writes the mapping into it. Only `DaemonConfig::load_on` refuses the key on disk.

| Method | What it does |
|---|---|
| `os_user_for_github(login) -> Option<String>` | the mapped OS user, or `None`. **No default arm** |
| `mapping_for_os_user(os_user)` | the row for the local peer-trust path that starts from a uid |
| `first_github_user()`, `is_empty()` | whether, and to whom, the deployment is enrolled |
| `owned_by_supervisor(rows)`, `is_owned_by_supervisor()` | a holder over rows `tddy-supervisor` owns: lookups as usual, enrolment refused `OwnedBySupervisor` |
| `enrol_first_login_on(fs, config_path, github_user, os_user)` | the one mutation, into the `users.yaml` beside `config_path` — below |
| `while_rewriting_config_file(rewrite)` | runs a rewrite of the daemon's config file under the same lock as enrolment |

`DaemonConfig::os_user_for_github` delegates to it. Its **behaviour is unchanged** — a linear
search, `None` for an unmapped login, no default arm — and it returns `Option<String>` because a
borrow cannot escape the rows' lock.

⚠ **A sharp edge, documented rather than removed.** Because clones share the rows, code that clones
a `DaemonConfig` to build a *different* configuration — a test fixture, a variant for a second
daemon — shares the rows with the original, and an enrolment through either is seen by both. Build
an independent holder (`LiveUsers::new(rows)`) where independence is meant.

Two locks, deliberately separate: `rows` (an `RwLock`) for lookups, and `file_writes` (a `Mutex`)
held across every write. A lookup never waits on file I/O. `DaemonConfigService`'s `UpdateConfig`
rewrites `daemon.yaml` under `file_writes` and enrolment writes `users.yaml` under it, so the two
writers never interleave. `UpdateConfig` writes no `users.yaml`: its wire message carries no mapping,
so enrolment is that file's one writer.

### `enrol_first_login_on` — the one-time write

A desktop install has nobody to write `users.yaml`. Its first login, from its own window, is written
down instead (`tddy-daemon-auth`'s `FirstLoginEnrolment` decides *when* —
[auth-service.md](../../tddy-daemon-auth/docs/auth-service.md#first-login-enrolment)). The kernel
owns *how*:

- **`LiveUsers::enrol_first_login_on`** refuses `OwnedBySupervisor` on a supervised holder, derives the
  `users.yaml` beside the daemon's config (a config path with no parent directory is a
  `ConfigNotWritable` refusal, never a guess relative to the working directory), takes `file_writes`,
  re-checks that no row exists inside it, writes the file, and only then pushes the row into memory.
  Of two first logins racing, exactly one is enrolled and the other is refused `AlreadyEnrolled`.
  When the write fails nothing is applied, so a daemon never admits a login it could not record.
- **`first_login_enrolment::enrol_first_login_on(fs, users_path, …)`** is the file half. It re-reads
  `users.yaml` from disk (the file, not the caller's snapshot, decides whether somebody is already
  enrolled) and writes the one row back atomically (`write_atomic_labelled`) — a half-written mapping is
  a daemon that will not start. **A missing `users.yaml` is refused `ConfigNotWritable`**, never read
  as an empty mapping: the daemon loaded it at start, so a file that has gone is not one to resurrect.
  `daemon.yaml` is left byte-for-byte unchanged.

`EnrolmentRefusal`:

| Variant | When |
|---|---|
| `AlreadyEnrolled { github_user }` | `users.yaml` already names somebody. Enrolment is once per deployment; a second account is added deliberately, never by signing in |
| `ConfigNotWritable { reason }` | `users.yaml` cannot be read (including missing), parsed, or rewritten — read-only, owned by another account, or gone |
| `OwnedBySupervisor` | the mapping is `tddy-supervisor`'s; a login is mapped by its operator editing `users.yaml` |

**Enrolment is not a fallback for the lookup, and must not become one.** A default arm in
`os_user_for_github` would answer "no mapping" every time, for every GitHub account on earth.
Enrolment writes the row *once*, on a deployment that has none, and the unchanged lookup then finds
it; a second, different login on an enrolled deployment is refused exactly as on a server. Adding a
second account deliberately is `#keyring` 8/9 ([#515](https://github.com/uppin/tddy-coder/pull/515)).

**Known limits.**

- **`UpdateConfig` loses comments.** It re-serialises `daemon.yaml`, so an operator's YAML comments
  do not survive a save; it needs a comment-aware YAML editor, tracked in the backlog
  (`docs/dev/todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md`). Enrolment
  rewrites only `users.yaml`, whose one row it writes whole.
- The free function `first_login_enrolment::enrol_first_login_on` is public and does **not** take
  `LiveUsers`' file lock. Its only production caller is `LiveUsers::enrol_first_login_on`; call that.
- The file write is synchronous, on whatever task calls it. It happens once per deployment.

`tests/first_login_enrolment_acceptance.rs` pins the first login written to `users.yaml` with
`daemon.yaml` byte-identical, a second account refused, and an unmapped login still resolving to
nobody; the library's `users_file.rs` pins both sources, the root-owned check and the missing file;
its `lib.rs` pins a `users:` key refused and the mapping never serialised; its `live_users.rs` pins
a supervised holder refusing to enrol and a missing `users.yaml` refused with nothing written.

## `pending_login_ttl`, `open_vault_idle_ttl` — two settings read here and meant elsewhere

`GitHubConfig.pending_login_ttl_seconds` (how long a sign-in's GitHub token may wait in memory for
its credential vault, and so how long that sign-in may choose the vault's passphrase) and
`GitHubConfig.open_vault_idle_ttl_seconds` (how long an open vault may go unused before the daemon
closes it) are both a plain **`Option<u64>`** of seconds, `#[serde(default)]`. This crate reads
them and nothing more:

- absent → `None`; a whole number → `Some(n)`, **including `0` and values past any limit**;
- a negative or non-numeric value fails the config load, and serde_yaml names the field path
  (`github.open_vault_idle_ttl_seconds: invalid type: …`).

**What the numbers mean is `tddy-daemon-auth`'s** (`vault_lifetimes::VaultLifetimes::of`, where
the credential vaults are built): the defaults (600 s; the refresh-token lifetime), the ceiling (the
refresh-token lifetime, past which the **daemon does not start**) and `0` = never — see
[auth-service.md § Credential vaults](../../tddy-daemon-auth/docs/auth-service.md#credential-vaults).
The ceiling is `tddy_github::REFRESH_TOKEN_TTL`, and the meaning lives where the vaults are built,
not in a crate with seventeen dependents that only parses the setting.

`GitHubConfig.dev_vault_without_passphrase` (`Option<bool>`, `#[serde(default)]`) is read here the same
way and meant in `tddy-daemon-auth` too: it opens every vault under the empty passphrase on a stub
daemon, and stops any other daemon at startup — see
[auth-service.md § Development vaults without a passphrase](../../tddy-daemon-auth/docs/auth-service.md#development-vaults-without-a-passphrase).

`pending_login_ttl.rs` and `open_vault_idle_ttl.rs` now hold only their module doc and the parsing
tests (absent, `0`, a value past the ceiling read as given, and the two refusals naming the
setting), so `config.rs` carries each field and a one-line pointer.

## `peer_forward_timeout_secs` and `CommonRoom` — how long a forward to a peer waits

`DaemonConfig.peer_forward_timeout_secs` (`u64`, default **30**, taken from
`peer_forwarding::PEER_FORWARD_TIMEOUT`) bounds how long a daemon waits for a peer in the common room
to answer a forwarded unary RPC, or to open a forwarded server stream. `peer_forward_timeout()` returns
it as a `Duration`, clamped to at least one second, so `0` means one second (as for
`spawn_worker_request_timeout_secs`). An absent key means 30 s.

`peer_forwarding::CommonRoom` is the handle every forwarding call goes through. It holds an
`Arc<dyn PeerForwarder>` — the transport, a port defined in `tddy-daemon-extensions` — and that
deadline, built once with `CommonRoom::new(forwarder, &config)`; `is_connected()` says whether a peer
can be reached at all, and `forward_timeout()` gives the deadline. `forward_to_peer`,
`forward_to_peer_within` (an explicit deadline, for a call the peer spends minutes serving) and
`forward_server_stream_to_peer` are its methods. The deadline rides with the handle because it is the
one thing every call site already holds, and because a process-wide value would be shared by the
several daemons the e2e tests run in one process.

The kernel owns the forwarding **policy** and the transport owns the **carrying**: every transport
gets the same deadline, the same stream idle rule and the same errors, because they are applied here
rather than inside each implementation. The kernel names no LiveKit crate; the LiveKit integration
implements the port (see [`tddy-daemon-livekit`](../../tddy-daemon-livekit/docs/livekit-service.md)),
and a daemon with no transport wired holds `NoPeerForwarding`, for which `is_connected()` is false and
every forward is a `FailedPrecondition` naming the call and the peer.

- A forward that reaches its deadline fails `DEADLINE_EXCEEDED` with `forwarding {service}/{method} to daemon {peer_id}: no answer within {N} s` (`peer_forward_deadline_status`): it names the daemon asked and the seconds waited, and nothing about why it was silent.
- The **open** of a forwarded stream waits `forward_timeout()`. The idle wait **between frames** of a
  forwarded stream is the fixed `PEER_FORWARD_STREAM_IDLE_TIMEOUT` (30 s), not a setting: it is held
  above the roster's service threshold by a test and below `ROSTER_KEEPALIVE_INTERVAL * 2` by a
  compile-time assertion.
- The loop that carries a forwarded stream's frames is `stream_relay::Relay { idle_timeout, decode_frame,
  idle_status }` with `run(frames, tx)`, separate from `CommonRoom` so the idle policy runs without a LiveKit
  room. The timeout is **per frame**: every frame restarts it, so a peer emitting keep-alives while it waits
  on a clone is never cut off, and one that goes silent ends the relayed stream with an error, never a short
  success.
- A timeout is `DeadlineExceeded` naming the seconds waited. A peer that has left the common room is
  still refused up front (`refuse_departed_daemon`), never waited out.
- A relayed stream ends at the first terminal frame: a peer's error frame is relayed once, and a frame
  that cannot be decoded ends the relay with that error. A consumer that drops its receiver releases the
  transport's stream no later than the idle timeout.
- Every start forwarded to a peer — the remote managed worktree's split start, the agent-clone provision
  and the plain `StartSession` forward — is a **relayed stream with no overall deadline**:
  `peer_calls::forward_start_session_relaying(room, peer, req, relay)` opens `StreamStartSession`, hands
  every non-terminal `StartSessionEvent` to `relay` as it arrives, and returns the peer's result. The open
  waits `PEER_FORWARD_STREAM_IDLE_TIMEOUT`, not `peer_forward_timeout_secs`, and each frame restarts the
  idle window; the peer's keep-alives (every 5 s for a start's whole life) keep a live start open.
- A start forward's failure is `ForwardedStartFailure::{PeerAnswered(Status), PeerSilent(Status)}`,
  decided by the relay rather than by a status code: `stream_relay::RelayFailure::Peer` for any status the
  peer sent (its own `DEADLINE_EXCEEDED` included) and for an undecodable frame, `Silent` only for the idle
  expiry (`CommonRoom::forward_server_stream_classified`). A refusal the transport returns before the
  stream opens is `PeerAnswered`; only silence is `PeerSilent`. The other stream callers keep a plain
  `Status` through the same loop.

## `session_start_timeout_secs` — how long a whole session start may take

`DaemonConfig.session_start_timeout_secs` (`u64`, default **600** — the bound Telegram used to apply
on its own) and `session_start_timeout()` (clamped to at least one second, as
`spawn_worker_request_timeout_secs`). `tddy-agent-launch`'s `start_here` runs every start under it.

## `git.network_timeout_secs` — how long a remote git operation may take

`DaemonConfig.git.network_timeout_secs` (`u64`, default **300**) and `network_timeout()` (clamped
to at least 1 s). Applied once at daemon and desktop startup via
`tddy_git::set_git_network_timeout`, beside `set_git_ssh_command`. It bounds every remote
operation `tddy-git` runs — fetches, pushes, base-ref resolutions — through the bounded runner
(see [`tddy-git`](../../tddy-git/docs/architecture.md)): a remote that never answers costs at most
the bound on a blocking-pool thread, never an async worker, and the failure names the bound.

## `session_stop` — how long a session stop waits before SIGKILL

`DaemonConfig.session_stop: SessionStopConfig` (its own module, `config/session_stop.rs`),
`session_stop.grace_secs` (`u64`, default **30**) and `session_stop.capture_budget_secs`
(`u64`, default **10**). A `terminate_session` task SIGTERMs the
agent, waits the grace, captures it within the budget when the grace runs out while it is
still alive, then SIGKILLs it; `stop_answer_deadline()` is the grace plus the capture
budget plus slack, and a `SignalSession` or `TerminateSession` forwarded to another
daemon waits that deadline instead of the default forward timeout, so a forwarded stop
outlives the grace and the capture.

## `peer_calls` — typed RPCs forwarded to a peer

`peer_calls` holds the sixteen typed forwards over `CommonRoom`: each encodes its request, forwards it
to the peer's service and method, and decodes the answer. The unary ones go through one private
`forward_unary`; a body that does not decode is `Internal`, `"decode <ResponseType>: …"`.

| Family | Functions | Service |
|---|---|---|
| session | `forward_start_session_relaying` (relayed start, `ForwardedStartFailure`), `forward_stream_start_session`, `forward_delete_session`, `forward_preview_close_session`, `forward_close_session` (a split session's codebase half, closed on its daemon) | `session.SessionService` |
| exec tool | `forward_stream_execute_tool` | `exec_tools.ExecToolService` |
| tasks | `forward_cancel_task` (a split start's codebase half; a `CancelTask` addressed to a peer) | `tasks.TaskService` |
| project | `forward_add_project_to_host`, `forward_set_project_default_branch`, `forward_set_project_accounts` | `project.ProjectService` |
| session files | `forward_upload_staged_attachment_chunk`, `forward_list_staged_attachments`, `forward_delete_staged_attachment`, `forward_read_host_document`, `forward_stream_read_host_document` | `tddy_service::SESSION_FILES_SERVICE` |

They are tested over a scripted `PeerForwarder` (`tests/peer_calls.rs`): the service, method and
encoded body carried, a garbage answer as `Internal`, and a stream relayed frame by frame. The
LiveKit plugin's `*_via_livekit` re-exports of these are gone (`#flat-ports` 16/16, #1488): the
session-forwarding callers they were held for name the api now.

**The `PeerCalls` port** (`peer_calls_port`, re-exported from `peer_calls`) is the object-safe form
of the same surface, for a caller that may name the api only: `is_connected`, `forward_timeout`, the
two boxed generic forwards (unary bytes; a server stream taking its frame decoder as a boxed
closure) and the two host-document forwards. `CommonRoom` implements it in the api, so the room's
injection is unchanged — the wiring builds the room exactly as before, and a caller holds the port
where a room type would be an implementation dependency.

## `keyring.group_secret` — which peers may hold this daemon's credentials

`DaemonConfig.keyring: Option<KeyringConfig>` is `#keyring` 6/9's one setting:
`KeyringConfig { group_secret: Option<String> }`. Absent means this daemon propagates credentials to
**nobody** — not "to everyone in the common room". Room membership carries no attestation that a
participant runs `tddy-daemon` (`docs/ft/daemon/livekit-peer-discovery.md` § *Trust model*), so
handing out a person's GitHub credential to anything holding the room's LiveKit credentials is the
property `tddy-credential-sync` exists to remove — and a daemon with no fleet (a desktop install,
most of the time) is the common case for leaving this unset.

The secret itself never travels: a peer proves it holds the same one by an HMAC over a fresh
challenge (`GroupSecret::proof_for`/`verifies` in `tddy-credential-sync`), never the secret in the
clear. It is one of two independent checks a peer must pass before it receives anything — the other
is `#keyring` 1/9's Ed25519 signature — and this crate carries only the configuration value; the
checks themselves live in `tddy-credential-sync`, which this crate does not depend on.

## `screen_sharing` — where the bridges and x11vnc are found

`ScreenSharingConfig` holds `vnc_binary_path`, `rdp_binary_path`, `x11vnc_binary_path` and
`x11_socket_dir`, every one an empty string by default. `resolve_vnc_binary_path` and
`resolve_rdp_binary_path` try the explicit path, then a sibling of `current_exe()`, then the bare
name on `PATH`. `resolve_x11vnc_binary_path(&ScreenSharingConfig)` has no sibling step: x11vnc is a
system package and never shipped beside tddy, so an unset path is `x11vnc` on `PATH`. An empty
`x11_socket_dir` means `/tmp/.X11-unix`, which `tddy-host-service`'s `x11_displays` applies. None of
these resolvers checks that the file exists; the tooling probe does that
(`binary_is_present`). `tests/x11vnc_binary_resolution.rs` holds the x11vnc resolver.

## `notification_markdown` and `agent_notification_limits` — an agent notification's body

Kernel-owned because more than one surface renders the same agent-written body; both live in the
kernel's [`:api`](../../api/BUILD.bazel) (`tddy-daemon-kernel/api`), so a surface that needs only
them depends on the api, not on the kernel:

- `notification_markdown::to_telegram_html(md)` — `pulldown-cmark` events to Telegram's HTML subset:
  `b`, `i`, `code`, `pre`, `a` (headings bold, list items as `•` lines); every other construct,
  raw HTML included, is escaped text. `to_plain_text(md, max_chars)` flattens the markup and cuts at
  a character boundary with `…`; `escape_html(text)` escapes `& < > "` for the words that are not
  markdown (a title, a label).
- `agent_notification_limits::validate_agent_notification(title, body)` — title 1–`MAX_TITLE_CHARS`
  (200) characters after trimming, body at most `MAX_BODY_CHARS` (2,000); the `Err` names the part
  that is too long, worded for the agent that sent it.

Tests: `tests/notification_markdown_unit.rs`, `tests/agent_notification_limits_unit.rs`.

## `agent_list_mapping` and `daemon_hook_urls` — two daemon-wide helpers with no session state

`agent_list_mapping` maps the daemon's `DaemonConfig` agent definitions to the `AssistantEntry` list a
client reads. It moved here from `tddy-discovery` (#flat-ports 6/16): the mapping is the daemon's own
ListAgents vocabulary — its config entries and its model registry's assistants — so the kernel that owns
both no longer reaches into the discovery implementation for it.

`daemon_hook_urls` lives in the config library (`tddy_daemon_kernel_config::daemon_hook_urls`,
#flat-t4 65). It holds `advertise_daemon_url`, `local_daemon_hook_url` and the private
`DEFAULT_WEB_PORT`: where a hook command reaches this daemon (its own web listener on loopback when
nothing is configured) and the URL it advertises to peers. The port default is defined here and nowhere
else, since a hook posting to the wrong port fails silently. Each is a function of the config alone.

## `os_user_resolution` — a session token to its OS user

`resolve_os_user(config, user_resolver, session_token)` maps a caller's session token to the OS user the
daemon runs its work as: `Unauthenticated` when the resolver knows no such session, `PermissionDenied`
when the GitHub user has no OS user in `config`. It is a free function so a family handler above this
crate authenticates a caller exactly as the session host does, without holding the host.
`tddy-session-lifecycle` re-exports the module at its old path.

## `privilege` and the run-as-user machinery — starting a child as another OS user

Every daemon spawn as another OS user — `tddy-spawn`'s `clone_as_user_with_env` and `spawn_as_user`,
and the run entry points `run_capture_as_user`, `run_output_as_user`, `start_output_as_user` — goes
through one path. Since `#flat-ports` p10 (#1481) its two halves live apart, each in its owner:

- **The account resolution, privilege planning and child environment** are the
  `tddy-daemon-kernel-privilege` **library** (`privilege/`), re-exported at
  `tddy_daemon_kernel::privilege_drop` and reaching the callers that no longer hold a kernel edge
  (`tddy-cli-sessions`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`) directly.
  Beside the passwd lookups below it also holds `home_dir_for_user` and the per-user
  `~/.tddy/config.yaml` read (`TddyUserHomeConfig`, `load_tddy_user_config_on`,
  `spawn_path_extra_for_home`, re-exported from `user_paths`).
- **The fork-and-stage machinery and the run entry points** are `tddy-spawn`'s
  (`tddy_spawn::pre_exec_stages`, `tddy_spawn::spawn_as_user`, `tddy_spawn::toolchain`), the spawn
  subsystem being their owner; `tddy-daemon-rpc` and the rest resolve them through
  `tddy_spawn::spawner::…` as before.

The path itself:

1. **`resolve_target_account(os_user) -> TargetAccount`**, in the parent: the passwd entry (`name`, `uid`,
   `gid`, `home`) and the supplementary group list from `getgrouplist(3)` — the NSS walk `initgroups(3)`
   would otherwise do after the fork. A failure to enumerate the groups is an error, never a short list.
2. **`plan_privilege_change(target) -> Result<PrivilegeChange, CannotBecomeUser>`**, still before any
   fork, comparing **effective** ids (`EffectiveIdentity::current()`; `plan_privilege_change_from` takes
   the identity explicitly for tests). Same uid **and** gid → `PrivilegeChange::None`. Root →
   `Drop(target)`. Anything else is refused, including a matching uid with another gid, which could not
   `setgid` either. `CannotBecomeUser`'s message names both users and says a supervised host brokers
   such spawns through `tddy-supervisor`.
3. **`StagedCommand::new(command, label, change).spawn() -> StagedChild`** installs the `pre_exec` and
   spawns. The child makes only async-signal-safe calls: it writes a 5-byte record (stage byte + its
   pid, little-endian) to a close-on-exec pipe **before** each step — `Forked`, then for a `Drop`
   `Groups` / `Gid` / `Uid` around bare `setgroups` / `setgid` / `setuid` — and `Exec` last, immediately
   before `execve`. No environment writes (`HOME` is set on the `Command`, before the fork), no NSS, no
   allocation.
4. A watcher thread runs **`watch_stages(reader, label, heartbeat) -> StageOutcome`**: it logs
   `spawn <label> pid=<n> reached <stage>` per record and, while a step is outstanding,
   `spawn <label> pid=<n> still at <stage> after <n>s` every `STAGE_HEARTBEAT` (5 s). A successful exec
   closes the pipe; EOF after `Exec` is `Execed`, earlier is `StoppedAt(stage)`, none is
   `NothingReported`. The thread ends by itself at EOF; callers that do not need the outcome drop the
   handle.

Things a reader of the code would otherwise rediscover:

- **Every spawn forks, same-user children included.** `pre_exec` forces std's fork path (no
  `posix_spawn`); the closure is async-signal-safe, so that is safe in the multi-threaded daemon, and it
  is what makes a same-user child report `forked` → `exec` too.
- **A record names the step being entered, not the one finished**, so a child stuck inside `setgroups`
  shows `still at groups`.
- **An `execve` that fails after the `Exec` record** is reported by the watcher as `Execed` while
  `spawn()` returns the exec error — the `Command`'s own error is authoritative; the stage log says only
  that the child got as far as calling exec.
- **A non-root daemon now gets `CannotBecomeUser` before forking** instead of an `EPERM` from the child.
  `tddy-host-service`'s key and tooling probes surface it as their error string; `tddy-daemon-rpc`'s model
  probe as `FailedPrecondition("model probe failed: …")`.
- On macOS the pipe is made close-on-exec with `fcntl` after `pipe(2)` (there is no `pipe2`), as std's
  own pipes are there.

Tests: `tddy-daemon-kernel-privilege`'s `tests/privilege_change_acceptance.rs` (plan and refusal,
account resolution) and `tddy-spawn`'s `tests/pre_exec_stages_acceptance.rs` (stage order of a real
same-user child, the heartbeat on a
test-owned pipe, record encoding). `tddy-spawn/tests/pre_exec_safety.rs` scans the spawn paths for
`set_var` / `initgroups`.

## Per-OS-user sockets (`owner_socket`, `agent_tool_sockets`)

A server daemon serves **one** socket per OS user — the **user daemon socket** — on which a session of
that user reaches the daemon's whole RPC roster and the host-session service (`tddy-agent-launch`'s
`HostSessionSockets` registers itself there as a `UserScopedService`). It is bound owner-only for one
user, or adopted from `tddy-supervisor`. It lives in this crate because its consumers
(`tddy-agent-launch`, `tddy-session-split`) sit below `tddy-daemon` and cannot name anything in it, and
`tddy-session-split` is itself a dependency of `tddy-agent-launch`. The supervisor side is
[tddy-supervisor's host-sockets.md](../../tddy-supervisor/docs/host-sockets.md).

### `owner_socket` — bind owner-only, adopt what the supervisor made

| Item | What it does |
|---|---|
| `OwnerSocketKind { setting, noun }` | which kind a refusal is about: `USER_DAEMON` (`users.yaml`, the user's daemon socket) or `HOST_SESSION` (`host_sockets`, the embedded host's host-session socket) |
| `bind_owner_only_on(fs, path, os_user, kind)` | `<data dir>/run/<user>/<file>`: the run dir `0711`, the user's dir narrowed to `0700` **before** the socket exists in it, the socket `0600`, then `chown` of socket and directory to the user. A daemon not privileged to `chown` to another uid **refuses** — naming `kind.setting` — and `undo` removes what it created; nothing is ever served wider than the user's own access |
| `ensure_dir_on`, `clear_stale_socket_on`, `chown`, `undo_on` | its steps. A stale file is replaced only if it is a socket owned by the daemon or the user and nothing listens on it |
| `descriptors_named(prefix, pid, LISTEN_PID, LISTEN_FDS, LISTEN_FDNAMES)` | `(user, fd)` for each descriptor named `<prefix><user>`, from fd 3; nothing unless `LISTEN_PID` is this process and the names count exactly `LISTEN_FDS` (at most 16) — a descriptor adopted for the wrong user would serve one user's sessions on another's socket |
| `adopt_descriptor_on(fs, user, fd, kind)`, `vet_on`, `require_listening` | adopt an inherited descriptor only if it is an open, listening (Linux) unix socket bound to a path whose file is a socket owned by that user with no group or other bits; anything else is closed |

### `agent_tool_sockets` — the user daemon socket

The socket acquisition lives in the child module `agent_tool_sockets/bind.rs` (`user_socket_fds`,
the inherited-socket adoption, `acquire_agent_tool_socket_on`, `bind_embedded_socket_on`), reached
through the `pub use` facades `agent_tool_sockets.rs` keeps for the callers in `tddy-daemon` and
`tddy-session-lifecycle`.

A consumer that only needs an OS user's socket bound takes the `AgentToolSocketBinder` port of the
kernel's interface (`ensure_bound_blocking(os_user, data_dir)`), which `AgentToolSockets` implements
(#flat-t4 65). Installing the roster, adopting inherited sockets and stopping stay on the concrete type,
for the composition root.

`AgentToolSockets::new(AgentToolSocketPlacement, Framing, Arc<dyn Fs>)`. The framing is what speaks RPC
over each accepted connection, chosen by the composition root. The handle holds the filesystem port
(`tddy_fs_contract::Fs`; the wiring passes `tddy_fs::DiskFs`) it binds, checks and removes socket files
through:

- **`Embedded`** (Tddy Desktop) — one socket per application **instance**,
  `$TMPDIR/tddy-agent-tools-<pid>-<n>.sock` (`next_embedded_socket_path`, `agent_tool_socket.rs`), so
  two instances on one data dir each serve their own. Bound lazily on the first session like a
  per-user socket, `0600`, and bound afresh at a new path when its file is gone or replaced (macOS
  clears `$TMPDIR`). Before binding, `clear_dead_instances_sockets_on` removes the sockets of instances
  whose process is gone (`kill(pid, 0)` → `ESRCH`) through `clear_stale_socket_on` — never a live
  process's, another account's, or one something listens on. Under `$TMPDIR` because the ~104-byte
  `AF_UNIX` limit leaves no room under a checkout path.
- **`PerOsUser`** (the `tddy-daemon` binary, unsupervised) — `<data dir>/run/<user>/daemon.sock`
  (`user_socket_path_for_user`), bound lazily on the user's first session through
  `bind_owner_only_on(…, USER_DAEMON)`. The user name must be one plain path segment and the path at most
  **103 bytes** (macOS `sun_path` is 104 including the NUL, Linux's 108; a macOS temporary directory
  alone spends ~65), else a refusal.
- **`Supervised`** (the binary with `TDDY_USERS_FILE` set, chosen in `runtime/build_context.rs`) — only
  the sockets `tddy-supervisor` handed over. The daemon derives and binds no path of its own; a user it
  was handed none for is refused, naming `users.yaml`, and one whose handed socket stopped accepting is
  refused saying to map the user and restart the supervisor.

`stop_serving` closes every socket the daemon bound and removes its file (a supervisor-made socket
stays where it is); dropping `AgentToolSockets` does the same, so no file outlives the sockets that
served it.

The handed-over sockets are read by `adopt_user_sockets_from_environment` → `user_socket_fds`
(prefix `USER_SOCKET_FD_NAME_PREFIX` = `user.`) → `adopt_user_descriptors_on`, before the daemon's own
listener adoption clears `LISTEN_*`, and passed to `adopt_inherited`; each is served where it is.

**A handed socket's path is never statted.** It sits in the user's `0700` directory, which the daemon's
own account may not search, so every stat of it is `EACCES`. A server remembers whose file it serves
(`ServedFile`). For a socket it bound (`BoundHere { identity }`), it is still served while the file at
the path has the `(dev, ino)` it bound, and only then removed by `stop_serving`. A handed socket
(`Handed`) is still served while its serve task is alive, and is never removed. A handed file deleted
under a live listener is therefore not noticed; the daemon could not recreate it either way, and only
restarting the supervisor does.

| Method | What it does |
|---|---|
| `install_roster(entries)` | the daemon's finished RPC roster, read at every `accept`: a socket bound before the roster exists serves it once it does. Each connection is opened with that framing (`RequestTransport::UnixSocket`) over a `MultiRpcService` |
| `install_user_scoped_service(service)` | a `UserScopedService` served beside the roster on every user's socket, made per socket for that user (`entry_for(os_user)`) — the host-session service |
| `ensure_bound(user, data_dir)` / `ensure_bound_blocking` | the socket path, binding or adopting and serving it first. A server this daemon bound whose file was removed or replaced (`(dev, ino)` changed) is dropped and the socket bound again; a handed one is never statted, and one that stopped accepting is refused — only restarting the supervisor recreates it |
| `stop_serving()` | stops every server and removes the files **this daemon bound** (still the same `(dev, ino)`); a socket the supervisor made is left for the supervisor, which hands it to the next daemon. Called last in `DaemonSessionHost::shut_down_children`, after the CLI sessions and workspace jails stop, so an agent still reporting while they stop is answered |

`ensure_bound_blocking` is safe on a runtime worker: its locks are `std` ones, held only across a
bounded run of syscalls (`getpwnam`, `mkdir`, `bind`, `chown`, a `connect` refused at once), never
across an `.await`. Only a user's first session pays for it; later ones `stat` the file the daemon
bound, or, for a handed socket, look only at whether its serve task is alive. It must
run inside a tokio runtime, which serves the socket.

Tests: `src/agent_tool_sockets_tests.rs` (owner-only path and modes, the roster served, one socket per
user, inherited adoption, descriptor parsing, path refusals, every placement,
`an_unsupervised_daemon_derives_one_socket_per_user_under_its_run_dir`,
`reads_each_user_socket_among_the_handed_over_ones`,
`a_supervised_daemon_derives_no_socket_path_of_its_own`,
`stopping_leaves_a_socket_the_supervisor_made_where_it_is`,
`a_handed_over_socket_is_served_though_the_daemon_may_not_stat_its_path`,
`a_second_session_is_served_the_handed_over_socket_the_daemon_may_not_stat` — both on a fake fs that
refuses every stat in the socket's directory —
`a_users_socket_whose_file_was_removed_is_bound_afresh_for_the_next_session`, and, root-only on
Linux, `a_daemon_that_cannot_search_the_users_directory::*`, which take the `daemon` account's
filesystem identity (`setfsuid`) before asking for `nobody`'s handed socket in a real `0700`
directory; CI runs unprivileged, so those run only in a root container). The supervisor's prefix is pinned against
this one by `tddy-session-lifecycle`'s `the_supervisor_and_the_daemon_share_one_user_socket_prefix`.

## See also

- [`packages/tddy-daemon/docs/connection-service.md`](../../tddy-daemon/docs/connection-service.md)
- [`docs/ft/daemon/host-worktree-services.md`](../../../docs/ft/daemon/host-worktree-services.md)
- [changesets/](./changesets/)

## `config` layout

Since `#flat-ports` p2 (#1472) the config **values** are their own library part,
[`tddy-daemon-kernel-config`](../../config/README.md) (`packages/tddy-daemon-kernel/config/`, flat
class `library`): `DaemonConfig` with its `Default` and field-level `impl`, `TelegramConfig`,
`ListenConfig`, `LiveKitConfig`, the serde defaults those name, the `LiveUsers` holder,
first-login enrolment and the `users.yaml` reader. `DaemonConfig::load_on` takes the filesystem
port and the mapping file's source as arguments; the crate reads no process environment and names
no deep type. The kernel's `config` module re-exports the whole library, so every
`tddy_daemon_kernel::config::…` path inside the daemon and its subsystems keeps resolving, and the
kernel keeps what reads this process and maps a value onto a consuming crate: the `TDDY_*`
override layers, the socket path's `XDG_RUNTIME_DIR` fallback, the `users_file::from_environment`
source decision, and the `sandbox_cgroup_config` / `agent_warmup_options` mappings. The library's
`toolchain::TddyToolchain` is the value naming where the tddy binaries are, with the pure rule that
picks the directory; `tddy_spawn::toolchain` reads the process and answers `toolchain(config)`.

The library's sources sit under `packages/tddy-daemon-kernel/config/src/`; `lib.rs` holds
`DaemonConfig` and the facades, and the modules that were `src/config/` are its siblings:

| Module | Holds |
|---|---|
| `agent_cli` | What is left of the agent binaries after `#agent-tools` 19/19 deleted `ClaudeCliConfig`, `CursorCliConfig`, `CliHarnessConfig`, the `DaemonConfig.{claude_cli, cursor_cli, cli_harnesses}` fields and every reader of them: `is_wrapper_shim_dir` (the `~/.superset/bin`-style shim test the daemon's tool host skips), `resolve_harness_binary_name`, `find_real_harness_in` / `find_real_harness_on_host` (`~/.local/bin`, then `PATH` without shims). The kernel has no agent type; an agent's binary is its spec's, resolved by `tddy_agent_launch::host_coding_agents::daemon_tool_host` |
| `removed_agent_keys` | `refuse_removed_agent_keys(&serde_yaml::Value)`, called by `DaemonConfig::load_on` on the untyped document: a top-level `claude_cli:`, `cursor_cli:` or `cli_harnesses:` is refused with a `RemovedAgentConfigError` — one `RemovedAgentKey { key, tool, moved }` per section, naming `<tddyhome>/tools/<id>.yaml` and where each field went (`binary_path` → `binary.command`, `claude_home_dir` → `home: { kind: path, path: <dir> }`, `cursor_home_dir` → `home.key`, `fullscreen` → `run.env`, `answer_wait_secs` → `coding_agent.answer_wait_secs`, `tddy_tools_path` → `tools/tddy-tools.yaml binary.command`, `daemon_url` → `listen.advertise_url`); a `cli_harnesses.<type>` entry names its session type's tool (`opencode-cli` → `opencode`) |
| `daemon_methods` | the second `impl DaemonConfig`: `load`, the accessors, `apply_*_env_override(s)`, `validate_for_relay` |
| `sections` | `RelayConfig`, `LocalConfig`, `KeyringConfig`, `GitConfig`, `SandboxCgroupConfig`, `IndexDaemonConfig`, `ProjectHomeConfig` with their defaults. `ProjectHomeConfig` holds only the retired `idle_stop_secs: Option<u64>` |
| `env_overrides` | `merge_timing_env`, `merge_telegram_env` and their parsers |
| `timings` | `AgentWarmupConfig`, `SessionRoomConfig`, their defaults and consts |
| `screen_sharing` | `ScreenSharingConfig`, `resolve_{vnc,rdp,x11vnc}_binary_path` |
| `sandbox_paths` | `SANDBOX_CONFIG_*`, `sandbox_config_os_token`, `resolve_sandbox_config_path{,_with}` |
| `access` | `GitHubConfig`, `UserMapping`, `AllowedTool`, `AllowedAgent` (`pub(crate)`: in-crate code names the module) |

The library's `lib.rs` re-exports the items a caller outside the crate uses, so
`tddy_daemon_kernel::config::…` paths are unchanged for them. **Seven items have no path outside
the crate:** `LocalConfig`, `KeyringConfig`, `SandboxCgroupConfig`, `GitConfig`, `AgentWarmupConfig`,
`SessionRoomConfig` and `AllowedTool`. A caller reads them through the `DaemonConfig` fields but
cannot name the types. To give one a public path, add it to a `pub use` in the library's `lib.rs`
(for example `pub use sections::{LocalConfig, …};`). `ListenConfig` and `LiveKitConfig` stay in
`lib.rs` because the serde defaults they name are not contiguous with them.

**There is no `supervisor:` section.** Whether a daemon spawns through `tddy-supervisor` follows from how it
was started (`TDDY_SUPERVISOR_SOCKET`, read by `tddy_spawn::supervisor_client::SpawnBackendChoice`), not from
config. `DaemonConfig::load_on` checks the untyped YAML before typed deserialization and refuses a top-level
`supervisor:` key with a message naming the block as obsolete and saying to delete it, rather than serde's bare
`unknown field` (`daemon_methods.rs`; pinned by `a_daemon_yaml_with_a_supervisor_block_is_refused_as_obsolete`).
`./install` removes the block from an existing `daemon.yaml` on upgrade.

**Retired keys load.** `DaemonConfig::retired_key_warnings()` returns one line per key a config still
carries that nothing reads any more — today `project_home.idle_stop_secs`, since a project's main is
no longer stopped for idleness. The daemon logs each line once at startup (`runtime::build`, target
`tddy_daemon::config`); an empty `project_home:` section yields none.
