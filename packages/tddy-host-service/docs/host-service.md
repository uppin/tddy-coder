# HostService (tddy-host-service)

Everything about the machines a daemon knows: the durable registry, each host's tooling probe, its
telemetry, the prompts it raises and the ssh keys it can be given — served as `host.HostService`.

## Where the code lives

The crate is the host subsystem plus the host-key path, and nothing else.

**Handler bodies live in inherent methods.** `#[async_trait]` expands each trait method's body inside a
macro, where the restructure engine cannot extract from it, so every `HostService` method's body is an
inherent `HostServiceImpl::<name>_impl` (`pub(crate)`) and the trait method only calls it
(`self.<name>_impl(request).await`). The two streaming methods name their stream types
(`MpscHostPromptStream`, `MpscHostStatsStream`) because an inherent method has no `Self::…Stream`.

| Group | Files | What is in them |
|---|---|---|
| `service.rs` | 1 | `HostServiceImpl` — the struct, the state it reads, the stats intervals, and the `HostService` trait impl, whose methods are one-line delegators to inherent `*_impl` methods |
| `service/` | 7 | the inherent `impl HostServiceImpl` blocks: `builders` (`new`, the `with_*` builders that inject each OS seam, the accessors, `cached_tooling`), `peer_forwards` (RPC-activity recording, eligible instances, addressed-daemon routing and the peer relays), `listings` (`list_eligible_daemons_impl`, `list_known_hosts_impl`, `get_host_tooling_impl`), `prompts` (`stream_host_prompts_impl`, `answer_host_prompt_impl`), `host_keys` (`add_host_key_impl` and its three steps, `list_host_key_candidates_impl`, `list_ssh_config_hosts_impl`), `stats_stream` (`stream_host_stats_impl`), `derived_hosts` (`list_derived_hosts_impl`) |
| `stream.rs` | 1 | `MpscHostPromptStream`, `MpscHostStatsStream` — the two server-streaming adapters |
| the registry | `host_registry`, `multi_host` | which machines exist, and which project lives on which |
| routing | `peer_routing` | `PeerRouting` — which daemon serves an addressed request ([below](#peerrouting--which-daemon-serves-an-addressed-request)) |
| the probes | `host_tooling`, `host_stats`, `remote_desktop_probe`, `host_desktop_targets` | what a host has, how busy it is, and whether a desktop on it can be reached |
| the prompt channel | `host_prompts`, `host_prompt_stream`, `host_messages` | the daemon-asks-the-operator mechanism and its wire mapping |
| the key path | `host_keypair`, `host_private_key`, `ssh_agent`, `ssh_agent_add` | the host RSA keypair, per-user private-key reading, and the agent protocol |
| ssh config | `ssh_config` | explicit OpenSSH `Host` aliases from an OS user's `~/.ssh/config` |
| derived hosts | `derived_hosts`, `coder_derived_hosts` | the hosts a daemon reaches through a remote shell: the `DerivedHostSource` port, `SshConfigDerivedHosts` over `ssh_config`, and `CoderDerivedHosts` over the caller's Coder accounts |
| `test_util.rs` | 1 | shared helpers, ungated, because the `tests/` suites reach for them |

**The key path lives here rather than with auth.** `AddHostKey` and `ListHostKeyCandidates` are
host-service methods, so the modules that serve them belong to the service that serves them — and
moving them here is also what cuts the `host_tooling ⇄ ssh_agent` dependency cycle, which no
crate boundary could have tolerated.

## Methods

| RPC | Purpose |
|---|---|
| `ListEligibleDaemons` | Eligible daemon instances for host selection (`instance_id`, `label`, `is_local`); sourced from `EligibleDaemonSource`. `is_local` compares against `local_instance_id_for_config`, the **routing** id, so it holds for a daemon carrying a configured `daemon_instance_id` or the startup-timestamp suffix |
| `ListKnownHosts` | Every host this daemon has a record of, live or not — one `KnownHostEntry` per host (`instance_id`, `label`, `online`, `first_seen_unix_ms`, `last_seen_unix_ms`, `repos_base_path`, `max_attachment_bytes`, `is_local`, `routing_instance_id`) — `routing_instance_id` is the id an online host answers RPCs on (its routing id, which differs from the durable `instance_id` when the daemon appends its startup timestamp), filled from `EligibleDaemonSource::routing_instance_id_of` for a peer and this daemon's own routing id for the local row, and empty for an offline host. Where `ListEligibleDaemons` answers "who can I route to now" and forgets a host the moment it leaves the room, this answers "what machines does tddy know about". **`online` is computed per call** by intersecting the durable registry with `EligibleDaemonSource::live_known_hosts()` (the roster keyed by **durable** host id, never the routing id) — it is never read from disk — and the serving daemon always has a row, flagged `is_local`. The registry is injected via `HostServiceImpl::with_host_registry`; the whole join, including that local-row guarantee, belongs to `HostRegistry::known_hosts`. Details: [host-registry.md](./host-registry.md) |
| `GetHostTooling` | What one host has installed and configured: the git identity its commits would carry, the state of the GitHub CLI there, and whether an ssh-agent is reachable for the host's OS user and what it is holding. Addressed by `daemon_instance_id` (empty = the daemon serving the call) and **routed before the caller is authenticated**. Each part of the answer carries a `ProbeOutcome` ahead of its findings, so "could not check" is never rendered as a negative finding. Details: [host-tooling-probe.md](./host-tooling-probe.md) |
| `StreamHostPrompts` | Server-streaming feed of the questions one host is waiting on **this operator** to answer. Each `HostPromptEvent` carries `prompt_id`, `daemon_instance_id`, `kind` (`HostPromptKind`), `subject` (what is being unlocked — never a secret), `host_public_key` (SPKI DER), `host_public_key_fingerprint` and `expires_at_unix_ms`. Filtered by the operator who raised the prompt, replays whatever is still outstanding to a late subscriber, sends a `heartbeat` every 10 s while quiet so a forwarded stream outlives the peer forward's 30 s idle timeout, announces each resolution (`HostPromptResolution`: answered, expired, cancelled, declined), and **watches `tx.closed()`** because the feed is otherwise silent by design |
| `AnswerHostPrompt` | Unary; answers one prompt with `encrypted_answer` — **RSA-OAEP(SHA-256) ciphertext under that event's `host_public_key`**, never a plaintext. Answerable once, and only by the operator who raised it; a prompt id that was never issued and one belonging to somebody else get the *same* rejection. Response is `{accepted, rejection_reason}` |
| `AddHostKey` | Unary, and **blocks for as long as the add takes**: it raises a passphrase prompt on `StreamHostPrompts`, waits for the ciphertext on `AnswerHostPrompt`, decrypts it, unlocks the OpenSSH key named by `subject` — read as the mapped OS user, out of their own home — and hands the identity to that user's ssh-agent. `subject` must be an **absolute** path; nothing expands `~`. Answers with `{added, outcome (AddHostKeyOutcome), fingerprint, failure_reason}` and never with anything derived from the passphrase |
| `ListHostKeyCandidates` | Unary; the private keys the caller's own OS user could load, out of their own `~/.ssh` — one `HostKeyCandidate` (`path`, `key_type`, `fingerprint`) per key **whose `.pub` sits beside it**, ordered by path. Every field comes from the public half, so no private key is opened to build the list, and every path offered is one `AddHostKey` accepts. Returns a list and never a failure: an absent, unreadable and empty `~/.ssh` are one answer |
| `ListSshConfigHosts` | Unary; the explicit OpenSSH `Host` aliases in the mapped OS user's `~/.ssh/config`, after `Include` expansion — one `SshConfigHost` (`alias`) per name, first-seen order, wildcard patterns skipped. Routed by `daemon_instance_id` like `ListHostKeyCandidates`. **Honesty is the opposite of key listing:** an unreadable or unparseable config is `ProbeOutcome::Failed` with an empty `hosts` list, never mistaken for "no aliases"; a missing or empty config with no includes is `Ok` with zero hosts. A brokered `cat` failure naming `No such file or directory` on stderr reads as the missing-config case, because the capture error carries that stderr. Parser: [`ssh_config.rs`](../src/ssh_config.rs), whose `Include` cycle set holds lexically normalized paths (`.` / `..` resolved without touching disk) — no in-process `canonicalize`, so a `0700 ~/.ssh` the daemon user cannot stat still lists. |
| `ListCoderWorkspaces` | Unary; the workspaces one Coder account can reach — one `CoderWorkspace` (`owner`, `name`, `status`, `running`) per workspace. Routed by `daemon_instance_id`, then the account's credentials are read through `CoderCredentialSource` before any network call, and the deployment is asked through `CoderWorkspaceSource` over HTTP, never the `coder` CLI. An account with no workspaces is `Ok` and empty; a locked vault, a rejected token and an unreachable deployment are `Failed` with distinct reasons. Ports: [`coder_workspaces.rs`](../src/coder_workspaces.rs) |
| `ListDerivedHosts` | Unary; the hosts this daemon reaches through a remote shell — one `DerivedHost` (`id`, `label`, `kind`, `parent_instance_id`, `target`, `usable`, `unusable_reason`) per host, where `target` is the `SessionTarget` a start on that host is addressed with. `parent_instance_id` is this daemon's routing id — the id the web addresses it with — so a derived host is offered under the daemon its parent names. Routed by `daemon_instance_id`, then each registered `DerivedHostSource` is asked for the mapped OS user's hosts; the SSH-config source (`SshConfigDerivedHosts`) lists the explicit aliases of that user's `~/.ssh/config` with id `<parent_instance_id>/ssh/<alias>`. The Coder source (`CoderDerivedHosts`, built per call for the caller's subject) lists each of their Coder accounts' workspaces with id `<parent_instance_id>/coder/<account_id>/<owner>/<workspace>`, usable when running and this daemon has the `coder` CLI; an account that cannot be listed is one unusable host with id `<parent_instance_id>/coder/<account_id>`, its label and the reason. A daemon that reaches none is `Ok` and empty; a source that cannot be read is `Failed` with the first failure's reason and still carries the hosts the other sources listed. Ports: [`derived_hosts.rs`](../src/derived_hosts.rs), [`coder_derived_hosts.rs`](../src/coder_derived_hosts.rs), handler in `service/derived_hosts.rs`; extra kinds register with `with_derived_host_source` |
| `StreamHostStats` | Server-streaming host telemetry — CPU, disk, memory and, where the platform provides one, load |

## How it is served

`tddy-daemon` owns the wiring. `runtime.rs` builds one `HostServiceImpl`, injects the live seams
through the `with_*` builders, and registers it three ways from the same `Arc`:

| Transport | Registration |
|---|---|
| Connect-HTTP `/rpc` | a `ServiceEntry` from `tddy_service::HostServiceServer::from_arc` |
| the LiveKit common room | the same `ServiceEntry`, pushed into the room's `MultiRpcService` |
| the local UDS socket | `HostServiceTonicAdapter`, a hand-written `#[tonic::async_trait]` impl — `tddy-codegen`'s `generate_tonic_adapter` is a stub — added to the **same** `Server::builder()` as `ConnectionService`, so a caller that reached `GetHostTooling` over the local socket before the split still does |

**Six of the nine methods route to a peer before the caller is authenticated.** A host question is
answered by the host it is about, and the daemon serving the call may not be that host — so the
routing decision is made from `daemon_instance_id` alone, ahead of the token. `tddy-daemon` hands
this crate the three things every such decision reads (the config, the roster and the token
resolver) as `ConnectionServiceImpl::routing_view`, and `to_tonic_status` is shared across the three
adapters so a refusal maps to the same code whichever service produced it.

**What the daemon kept.** `host_prompts::answer_before_expiry` is `pub` rather than `pub(crate)`
because `screen_sharing_service.rs` — which stays in `tddy-daemon` — consults it. That widening is
the seam's whole cost.

## `StreamHostStats` — host telemetry

One server-streaming RPC feeds the web's **Host Stats Footer**
([docs/ft/web/host-stats-footer.md](../../../docs/ft/web/host-stats-footer.md)) and the per-row
telemetry on the Hosts screen
([docs/ft/web/hosts-screen-telemetry.md](../../../docs/ft/web/hosts-screen-telemetry.md)) with
host-level readings for the daemon the client is addressing:

- `StreamHostStats(session_token)` → `stream HostStatsEvent`, carrying `cpu`, `disk`, `memory` and,
  where the platform provides one, `load`.

It authenticates `session_token` via the same GitHub → OS user path as every other method here, and is
addressed to the daemon participant directly (no `daemon_instance_id` payload — the LiveKit transport
already targets `daemon-{instanceId}`).

**Two cadences, one event.** The handler emits a full snapshot on subscribe, then runs two timers:
a fast tick (5 s) refreshing CPU, memory and load, and a slow tick (60 s) refreshing disk. Every
event carries the latest of all four, so a consumer never folds partial events together. Memory and
load ride the fast tick because they move on CPU's timescale; disk stays on the slow one because
enumerating mounts is the expensive read.

**A missing load average is reported as missing.** `sysinfo` implements `load_average()` only for
macOS, iOS, Linux, Android and FreeBSD, and returns an all-zero `LoadAvg` on every other target.
Forwarding those zeros would make an unsupported platform indistinguishable from an idle machine, so
`SysinfoHostStats::load_average` resolves the platform at compile time and returns `None` elsewhere;
the `load` block is then absent from the event rather than zeroed. Consumers render "no reading".

Backed by **`host_stats.rs`**: the `HostStats` trait — injected via
`HostServiceImpl::with_host_stats` so tests substitute a deterministic fake — with a
`sysinfo`-backed `SysinfoHostStats`. It reports:

| Method | Reading |
|---|---|
| `cpu_per_core_percent()` | utilization (0..100) of each logical core, core 0 first |
| `logical_cores()` | the core count, reported explicitly so a reader never infers it from a `per_core_percent` that is empty before the first sample |
| `memory()` | total and available physical memory, in bytes |
| `load_average()` | 1/5/15-minute averages, or `None` where the platform has none |
| `disk_for_project_dir()` | free/total capacity of the filesystem holding the default project directory |

A single long-lived `sysinfo::System` (constructed once with the service) backs CPU, memory and the
core list, so successive ~5 s-apart refreshes report real per-core deltas; the first sample reads ~0.
Disk resolution enumerates mounts and picks the filesystem whose mount point is the longest
**path-component** prefix of the project directory (`select_mount_for_path`), falling back to the
largest mount by capacity if none is a prefix. The default project directory resolves to
`$HOME/<repos_base_path_or_default>` (`DaemonConfig` has no explicit project-dir override today).

## `GetHostTooling` — the capability probe

One unary RPC reports what a host has **installed and configured**, as opposed to how busy it is —
backing the tooling cells on each Hosts row
([docs/ft/web/hosts-screen-tooling.md](../../../docs/ft/web/hosts-screen-tooling.md)):

- `GetHostTooling({session_token, daemon_instance_id})` →
  `{daemon_instance_id, git, github_cli, ssh_agent, remote_desktop, coder_cli}`.
  `HostCoderCli` carries `installed` and `version`: whether a `coder` executable is on the
  path the daemon's children are given, and the release it reports.
  `HostGitIdentity` carries `outcome`, `configured`, `user_name`, `user_email`, `failure_reason`;
  `HostGithubCli` carries `outcome`, `installed`, `authenticated`, `login`, `failure_reason`;
  `HostSshAgent` carries `outcome`, `reachable`, `keys` (`repeated SshAgentKey`) and
  `failure_reason`.

**Every outcome is distinguishable on the wire.** `ProbeOutcome` (`OK` / `FAILED` / `UNSUPPORTED`)
sits ahead of the findings in every block, so a probe that could not run is never collapsed into
"not configured" or "not installed". Collapsing them would put a fabricated fact in front of an
operator, and the two states send them to two different places. The enum is proto3, therefore open:
nodes extending this message add outcomes, and a consumer must treat only `OK` as licensing a
finding rather than listing the outcomes that do not.

**`login` is the host's `gh` login**, not the web session's user and not a `GITHUB_TOKEN` in some
environment. Three identities that can disagree, and the field's meaning is the narrow one.

**`reachable` is what separates an empty agent from an absent one.** Both arrive with an empty
`keys`, and they send an operator to two different fixes — load a key, or start an agent — so
whether anything answered is its own field rather than an inference from emptiness. `false` with
`OK` means no agent answered; `true` with an empty `keys` means one did, holding nothing.

**No `SshAgentKey` carries a path.** The agent knows a public key blob and a free-text `comment`,
commonly `user@host`, and does not know which file an identity came from. `fingerprint` is the
`SHA256:`-prefixed form `ssh-add -l` prints. Details, including what a supervised daemon can and
cannot reach: [host-tooling-probe.md § The ssh-agent](host-tooling-probe.md#the-ssh-agent).

**Routing precedes authentication.** `rpc_served_by_peer` runs before the `session_token` is
resolved, as it does for the roster RPCs and `ResolveWorkItemBase`. Two reasons, and both matter:

- *A relay must not judge a peer's user mapping.* The token is verified by the daemon that **serves**
  the call. Authenticating first would refuse an operator whose GitHub user maps to an OS user on the
  host being probed but not on whichever host their browser happens to be talking to — the relaying
  daemon would be deciding a question that is not its to answer.
- *A question about another host, answered locally, comes back wrong in a way that reads right.* The
  serving daemon's own git identity under the addressed host's name is indistinguishable from a
  correct answer.

Once local, the handler resolves `session_token` → GitHub user → OS user by the same path as every
other endpoint, and runs the probe on the **blocking pool**: two of the three parts shell out and
wait, the third blocks on a Unix socket, and `gh auth status` can reach the network, so a runtime
worker is not parked for its duration. The
response stamps `local_instance_id_for_config`, so a relayed answer names the host that produced it.

Backed by **`host_tooling.rs`** (with `host_tooling/{desktop_probes, readings, subprocess}.rs`) — the `HostToolingProbe` trait, injected via
`HostServiceImpl::with_host_tooling` so tests substitute a deterministic double, with a
`SubprocessHostToolingProbe` that runs `git config --global --get` and `gh auth status` as the
host's OS user under one 5 s deadline. Program resolution, the deadline's kill-and-reap, and the rule
that unrecognised output is a probe failure are in
[host-tooling-probe.md](./host-tooling-probe.md).

## `AddHostKey` and the prompt channel

Four RPCs let an operator **load a key into a host's ssh-agent from the browser**, with the key's
passphrase carried **encrypted end to end** — see
[docs/ft/web/hosts-screen-add-key.md](../../../docs/ft/web/hosts-screen-add-key.md). The mechanism,
and every decision behind it, is [host-add-key.md](./host-add-key.md); what belongs here is the RPC
surface.

**The daemon asks and waits.** `StreamHostPrompts` (server-streaming) carries the question,
`AnswerHostPrompt` (unary) carries the answer, and `AddHostKey` (unary) is the operation that raises
one and consumes it. A server stream plus a unary reply rather than the ACP bidi stream: it mirrors
`StreamWorktreeStats` + `CalculateWorktreeSize`, correlation is an explicit `prompt_id` rather than
an envelope sequence, and the reply stays a unary call that can be transport-restricted the way
`mint_local_token` is.

**A prompt belongs to one operator.** Both the feed and the answer filter on the GitHub user whose
session raised it — not the mapped OS user, because `config.users[]` can map two GitHub users to one
OS user and they would then see and burn each other's prompts. Replayed to every subscriber the feed
would disclose the private-key path one operator named to every other operator watching.
Cross-operator answers get the `UnknownPrompt` rejection an unissued id gets, and are refused
*before* the prompt's one answer is spent.

**A prompt expires (120 s) and is answerable once.** An unanswered prompt cannot pin an `AddHostKey`
call forever, and a repeatable answer would turn the endpoint into a passphrase-guessing oracle
against one prompt.

**Only ciphertext crosses the wire.** `HostPromptEvent.host_public_key` is the host's published SPKI
DER; the operator answers in plaintext to their serving daemon's prompt store over the local link,
and that daemon encrypts a peer's answer under the published key, so `AnswerHostPrompt.encrypted_answer`
is the RSA-OAEP(SHA-256) result. The registry keeps no copy — the ciphertext moves through a `oneshot`
to the waiting `AddHostKey` — and the plaintext exists only inside the serving daemon between the
answer and its encryption, and inside the decrypt, in process.

**Two `AddHostKey` failures are deliberately indistinguishable.** "This host cannot decrypt your
answer" and "that passphrase did not unlock the key" share one arm and one message string. Told
apart, they are an adaptive RSA-OAEP decryption oracle — one clean bit per query against the host's
long-lived key, from any authenticated session. The real cause goes to the host's log only.

**The key is read as the operator, from inside their own home.** `subject` is free text from a
browser, so `host_private_key.rs` confines it lexically to the mapped user's home and reads the bytes
with that user's own privileges through `spawner::run_capture_as_user`. There is no `canonicalize`:
statting a caller-chosen path would restore the file-existence oracle the single `KEY_UNREADABLE`
refusal closes, and the privilege drop is the real boundary anyway. Absent, unreadable and malformed
share that one refusal; `KEY_OUTSIDE_HOME` stays distinct because it is decided by the caller's own
input and account and discloses nothing.

**`daemon_instance_id` is honoured on all four**, mirroring `GetHostTooling`: empty means the daemon
serving the call, and a request addressed to a host this daemon is not gets `invalid_argument` rather
than a locally served answer. A key silently loaded into the wrong host's agent is a worse version of
the failure that handler's own comment warns about. Note the caveat these RPCs share with
`GetHostTooling` and ~20 others: `classify_peer_route` compares the **routing** instance id while
`ListKnownHosts` publishes the **durable** one, equal only while
`daemon_instance_id_append_startup_timestamp` is false.

**The pump's teardown is not optional.** A prompt feed emits only while an operator is adding a key,
so the send failure a handler normally learns from is never attempted; the pump `tokio::select!`s on
`tx.closed()`, as `packages/tddy-codegen/docs/server-streaming.md` requires, or it leaks one task per
subscription. `pending_prompt_pump_count()` exists on the service so a wire-level test can see a leak
that is otherwise unobservable.

Injected for tests via `HostServiceImpl::with_host_prompts`, `with_host_keypair`,
`with_ssh_agent_key_adder` and `with_host_user_files` — the OS seams only. The prompt, the
encryption, the decrypt and the key unlock run for real.

## Host lifecycle — `GetHostLifecycle`, `StartHost`, `StopHost`, `SetHostShutdown`, `ExtendHostShutdown`, `CancelHostShutdown`

A host advertises an optional **lifecycle** (`src/host_lifecycle.rs`): which operations it
supports (`HostLifecycleCapabilities`: start, stop, and the scheduled-shutdown set / extend /
cancel — `NONE`, `START_STOP`, `ALL_OPS`), its power state (`Running`, `Stopped`, `Starting`,
`Stopping`, `Failed`, `Unknown`) and its scheduled shutdown time. The schedule operations
default to `Unsupported` on the `HostLifecycle` trait; a provider that cannot schedule keeps
that refusal, and `NoLifecycle` overrides them to refuse naming its kind, as it already does
for start and stop.

`HostLifecycles` resolves a host id by its kind segment (`<parent>/coder/<account>/<owner>/<ws>`,
`<parent>/ssh/<alias>`, `<parent>/vm/<name>`, or a bare daemon instance id): Coder ids go to
the Coder provider, registered kinds to theirs (`with_kind_provider`), SSH and daemon hosts to
`NoLifecycle` (capabilities `NONE`, each operation refused naming its kind), and an unknown
kind is `UnknownHost`.

The Coder provider (`src/coder_lifecycle.rs`, `src/coder_rest.rs`) reads state over REST —
`CoderRestClient` asks `GET {url}/api/v2/users/{owner}/workspace/{name}` with the account's
`Coder-Session-Token`; `coder_power_of` maps the build status/transition, and the build
`deadline` is the scheduled shutdown only while the workspace runs. Start and stop run as
kept, `host`-labelled tasks (`host_start` / `host_stop`), made by the injected `LoggedProcesses`, executing
`coder start <owner>/<ws>` / `coder stop -y <owner>/<ws>` with only `PATH`, `HOME`,
`CODER_URL` and `CODER_SESSION_TOKEN` in the child's environment; starting a running or
starting workspace (and stopping a stopped or stopping one) is refused `NotApplicable`.

The Coder provider also serves the scheduled shutdown. `set_shutdown` turns auto-stop on
first when it is off — `PUT /api/v2/workspaces/{id}/ttl` with the distance to `at` as the
ttl, because Coder refuses an `/extend` on a manual-shutdown workspace — and then extends,
`PUT /api/v2/workspaces/{id}/extend` with the deadline as an RFC3339 UTC string (the same
encoding the workspace reader parses, written back without a datetime crate). `extend_shutdown`
moves the running build's deadline by at most `MAX_EXTEND_BY_MS` (24 h); `cancel_shutdown`
turns auto-stop off (`ttl` with `null`). Each operation reads the workspace first and refuses
before any change call — not running, the time in the past, nothing to extend, more than the
cap — maps a Coder 400/403 refusal to `Rejected` in Coder's own words (a 404 is `NotFound`,
anything else `Unusable` naming what was seen), and answers `state()` re-read after the
change: what is reported is what Coder now says, not what was asked. The provider's
capabilities advertise all five operations (`ALL_OPS`).

The six RPCs route to the host's parent daemon (the host id's first segment) before the
caller is authenticated, like every per-host RPC. `Unsupported` / `NotApplicable` answer
`FAILED_PRECONDITION` with the reason, `UnknownHost` answers `NOT_FOUND`, `Unreachable`
answers `UNAVAILABLE` and `Rejected` answers `PERMISSION_DENIED`. The daemon wires the
provider, `OsLoggedProcesses` and the shared task registry through `wire_coder`
(`tddy-daemon/src/coder_credential_source.rs`).

## Hosts roster — `ListHostRoster`, `WatchHostRoster`, `AddRosterHost`, `RemoveRosterHost`, `GetHostDisk`, `PutHostLaunchScript`, `GetHostLaunchScripts`, `GetHostLaunchScriptExample`, `InstallHostLaunchScripts`, `ProbeHostLaunchScripts`, `PutHostWorktreeLaunchScript`, `GetHostWorktreeLaunchScripts`

Every session keeps a **hosts roster** (`tddy-host-roster`): automatic entries (its own
host, its children's hosts, its work items' sessions' hosts) computed live, manual
entries and removed ids persisted in `host-roster.yaml` in the session dir. Each entry
carries live state: reachability with its reason, the lifecycle state above, the running
lifecycle task, and free disk. This crate owns only the serving half: the
`HostRosterPort` (`src/host_roster_port.rs`) in proto types, defined here because the
roster crate depends on this one for the lifecycle types — the service holds the roster
without a crate cycle. `NoHostRoster` refuses every call `FAILED_PRECONDITION` until the
daemon wires the roster with `with_host_roster`.

The four roster RPCs route to the daemon holding the session (`daemon_instance_id`)
before the caller is authenticated, then serve through the port with the caller's
subject and OS user; only the session's owner may change its roster. `WatchHostRoster`
sends the current roster, then the whole roster on every change. `GetHostDisk` routes
to the daemon it names and answers that daemon's own free disk, measured from its data
dir's filesystem through the `FilesystemSpaceProbe` port of `tddy-worktree-service`'s interface
(`with_filesystem_space`; `tddy-daemon` wires the `df -Pk` reader). With no probe wired it answers
`FAILED_PRECONDITION`. Roster errors answer
`NOT_FOUND` (unknown host, no such session), `PERMISSION_DENIED` (not the owner) and
`INTERNAL`, with the reason in the message.

Each roster host also caches **launch scripts** (`tddy-host-roster`'s `LaunchScriptStore`):
named bash files kept **per host, not per session**, in one file per tddy home,
`<tddy home>/hosts/launch-scripts.yaml`, keyed by the roster host id. Each script is stored with its exact body,
the SHA-256 of those bytes and the put time. Whichever session puts or installs a script, every
session started or resumed on that host finds it there: the start's one-call gate
(`tddy-agent-launch`'s `gate_for_launch`) reads the same file under the session's tddy home, logs
its decision at INFO with the session and host id, and **fails the start** when the file cannot be
read or parsed. It never falls back silently to the many-call path. Copies an older version cached in a session's
`host-roster.yaml` are not read (no migration). Those keys are carried through rewrites unused, and
a host is tailored again by re-running `PutHostLaunchScript` and `InstallHostLaunchScripts` once. `PutHostLaunchScript` stores one script
(replacing any script of the same file name; the name is a plain file name, never a
path), `GetHostLaunchScripts` reads the host's set (empty for a host with none), and
`GetHostLaunchScriptExample` answers the shipped example for the host's kind — the
Coder example for Coder hosts, the SSH example for SSH hosts — with that kind. Daemon
and VM hosts have no example: that is an error, never a guessed script. A put or read
for a host that is not on the caller's roster is `NOT_FOUND` and stores nothing. Each
script also carries the hash of the copy last installed on that host, empty when this
exact body was never installed there, so a put that changes the body reads
not-installed until it is installed again. The orchestrator reaches the same three
operations as the `PutHostLaunchScript`, `GetHostLaunchScripts` and
`GetHostLaunchScriptExample` task tools.

The roster also installs a host's cached scripts onto that host and probes them there.
`InstallHostLaunchScripts` writes each cached script to `~/.tddy/bin/<name>` on the
target through the host's remote shell — each body on its install command's stdin, so
bodies never cross as argv — makes it executable, runs the installed start script's
`--probe`, and answers the installed scripts with the probe's output. The answer is the
host's set as recorded, read back after recording, so each script answers `installed` with
its `installed_sha256` — the same as `GetHostLaunchScripts` reads next. The installed
hashes are recorded only when every write and the probe succeeded: installing for a
host with no cached scripts is `FAILED_PRECONDITION` and writes nothing, and an
unreachable target fails with the shell's own error and records nothing.
`ProbeHostLaunchScripts` runs only the installed start script's `--probe` and answers
its output; it starts no agent, clones nothing and creates no worktree. The
orchestrator reaches both as the `InstallHostLaunchScripts` and
`ProbeHostLaunchScripts` task tools.

A host's set can also be scoped to one repository's worktrees.
`PutHostWorktreeLaunchScript` stores one script for a host and a repository —
the repository named by its clone URL in any spelling, keyed by that URL with
scheme, user and `.git` suffix removed and the rest lower-cased, so every
spelling of one repository shares one set — and `GetHostWorktreeLaunchScripts`
reads the set back with the key the set was stored under. A put or read for a
host that is not on the caller's roster is `NOT_FOUND`, like the host-wide
pair. The one-call start manifest carries the session's repository set and the
host start script installs it into `<worktree>/.tddy/bin` in the same remote
call, before the agent launches; the launched agent's `PATH` finds the
worktree's bin first, then the host-wide `~/.tddy/bin`. The orchestrator
reaches both as the `PutHostWorktreeLaunchScript` and
`GetHostWorktreeLaunchScripts` task tools.

The roster's changes are watchable: the daemon's host-activity publisher (in the roster
crate, wired in `tddy-daemon` beside the poller) turns each roster update and each
lifecycle task's ending into one `host` notification of the roster owner's own session —
`shutdown scheduled for HH:MM` / `shutdown extended to HH:MM (was HH:MM)` /
`shutdown cancelled (was HH:MM)`, `added to the roster`, `started` / `stopped`,
`unreachable: <reason>` / `reachable again after 3m` (an outage is told once, 15 s after
it began), `start task <id> finished (exit 0)` / `stop task <id> failed: <message>` — so
a watch of the kind `host`, an automation trigger or `tddy-tools monitor` sees a host
change made anywhere, including in Coder's own UI, on the next poll.

## `PeerRouting` — which daemon serves an addressed request

`PeerRouting::new(config, eligible, Option<CommonRoom>)` holds this daemon's routing identity, the
peers it may route to (an `EligibleDaemonSource`, replaceable with `set_eligible_daemon_source`) and
the kernel `CommonRoom` a forward travels through. The value and its routing rules are in this crate's
interface (`tddy-host-service/api`, beside `EligibleDaemonSource`); carrying a call to the peer is the
`PeerForwarding` trait of `peer_forwarding`, in the implementation. It names no LiveKit crate: the
daemon's runtime builds the `CommonRoom` over the LiveKit forwarder and hands it in.

- `classify_daemon_route` / `classify_addressed_daemon_route` — `PeerRoute::Local` for an empty id or
  this daemon's, `Forward { peer_instance_id }` for an eligible peer, `FailedPrecondition` otherwise.
- `common_room_slot(rpc_name)` — the room, or `FailedPrecondition` `"cannot forward <rpc>: …"` when none
  is configured.
- `PeerForwarding::rpc_served_by_peer` and `stream_served_by_peer` — serve a unary or server-streaming RPC on the
  peer its `daemon_instance_id` names (`Ok(None)` means it is this daemon's own), at the service
  coordinate the caller passes.

Shared, not copied: `Clone` hands out the same roster and room, so the session host and the RPC
families above it agree on who owns a call. `tests/peer_routing.rs` covers local-versus-forward and
the no-room refusal. The LiveKit plugin builds one over the common room
(`tddy_daemon_livekit::peer_routing::peer_routing_over`).

## Testing

The suites travelled with the code they exercise:

| Level | Where |
|---|---|
| Unit | each module's own `#[cfg(test)]` — the probe classifications, the agent protocol, the registry's write policy |
| Handler | `src/host_add_key_handler_tests.rs`, `host_stats_handler_unit_tests.rs`, `host_tooling_handler_unit_tests.rs`, `known_hosts_handler_unit_tests.rs`, `ssh_agent_block_handler_tests.rs` — driven through the `host.HostService` trait, which is what the service now answers on |
| Integration | `tests/stream_host_prompts_rpc.rs`, `tests/peer_routing.rs`, `tests/coder_lifecycle_acceptance.rs`, `tests/host_lifecycle_rpc_acceptance.rs` |
| Component | `packages/tddy-web/cypress/component/HostsScreen*.cy.tsx` |

## See also

- [host-registry.md](./host-registry.md) — the durable record, and the routing-id/durable-id split
- [host-tooling-probe.md](./host-tooling-probe.md) — the capability probe and its outcomes
- [host-add-key.md](./host-add-key.md) — the encrypted prompt channel end to end
- [host-session-service.md](../../tddy-agent-launch/docs/host-session-service.md), in `tddy-agent-launch`, — the per-OS-user socket a tool session's `github_token` and `spawn_conversation` requests reach
- Sibling service: [`tddy-worktree-service`](../../tddy-worktree-service/docs/worktree-service.md)
- What stayed: [connection-service.md](../../tddy-daemon/docs/connection-service.md)
- Feature: [docs/ft/web/hosts-screen.md](../../../docs/ft/web/hosts-screen.md)
- [changesets/](./changesets/)
