# 2026-12-06 — rpi-5 is in the common room but never becomes an eligible daemon

**Category:** Known defect (investigation)
**Source:** Operator report: host `rpi-5` is missing from the new-session host picker and the
eligible-daemon roster. Read-only investigation of the Mac daemon (`LT-R1VXTH2V6H`, Tddy Desktop)
logs and state under `~/.tddy`, `~/Code/qape-hq`, and this repository's discovery code.

## Summary

rpi-5's daemon **is running and does reach the common room**: same LiveKit server, same API key
pair (the server admitted its self-minted token), same room `tddy-lobby`. But it joined **only as its
RPC participant `daemon-rpi-5`**. Its **discovery participant**, the bare identity `rpi-5` that
publishes the daemon advertisement, never appeared in the room. Peer discovery builds the eligible
list from advertisements on bare-id participants only, so rpi-5 is never listed. Every view built on
that list (host picker, roster, peer routing, project fan-out) leaves it out.

**Root cause (high confidence, not yet confirmed from rpi-5's own log).** A daemon starts peer
discovery only if its `livekit:` block names a joinable common room **at startup**. A daemon that
starts without one and **gains** it at runtime through `config.DaemonConfigService/UpdateConfig`
(the settings page) joins the room with its RPC participant but **never starts discovery**. Nothing
tells the operator: `UpdateConfig` reports `restart_required: []` for a LiveKit-only change. This
matches what the Mac saw exactly: `daemon-rpi-5` present, `rpi-5` absent.

Not the cause: version or capability checks, project or user matching, the LiveKit URL, the keys or
the room name. See [Hypotheses checked](#hypotheses-checked).

## Evidence

### 1. rpi-5 joined `tddy-lobby` as `daemon-rpi-5` only

From `~/.tddy/logs/daemon.2026-12-06T14-22-40`, the Mac daemon's log for 2026-12-05 17:52 →
2026-12-06 14:22. These are the only `rpi` lines in any Mac daemon or webrtc log:

```
11:35:50.156 [INFO] [tddy_livekit::participant::serve] [LiveKit] ParticipantConnected ParticipantIdentity("daemon-rpi-5")
11:35:50.184 [INFO] [tddy_daemon_livekit::livekit_peer_discovery] common_room_discovery: ParticipantConnected identity=ParticipantIdentity("daemon-rpi-5")
11:35:50.186 [INFO] [tddy_daemon_livekit::livekit_peer_discovery] CommonRoomPeerRegistry: synced 1 remote daemon(s) from LiveKit room snapshot
```

The registry count stays at **1** (the udoo) straight after rpi-5 joins. That one remote daemon is
`mantas-udoo-ros`, which the Mac serves `ListSessions` for in the same seconds.

### 2. A routing attempt to rpi-5 was refused 22 minutes later

```
11:58:18.533 [INFO] [tddy_host_service::peer_routing] ExecuteTool: rejected daemon routing: unknown or not connected daemon_instance_id "rpi-5": peer is not in the current eligible daemon list (configure livekit.common_room and ensure the peer is in the same LiveKit room)
```

### 3. A healthy peer shows both identities; rpi-5 shows one

Distinct `common_room_discovery` participant identities per Mac log file (session suffixes and
browser ids collapsed):

| Log file | `mantas-udoo-ros` (bare, discovery) | `daemon-mantas-udoo-ros` (RPC) | `rpi-5` (bare, discovery) | `daemon-rpi-5` (RPC) |
|---|---|---|---|---|
| `daemon` (2026-12-06 14:22 → now) | 4 | 2 | **0** | 0 |
| `daemon.2026-12-06T14-22-40` | 9 | 9 | **0** | **1** |
| `daemon.2026-12-05T17-52-32` | 7 | 7 | **0** | 0 |
| `daemon.2026-12-04T17-27-42` | 0 | 0 | **0** | 0 |

The udoo answers RPCs as `mantas-udoo-ros` (for example `17:52:38.807 … RPC received from
Some(ParticipantIdentity("mantas-udoo-ros"))`) and advertises under that bare id. rpi-5 never had a
bare-id participant in the room.

### 4. rpi-5 was never registered, in any log

`CommonRoomPeerRegistry: synced N remote daemon(s)` across every retained log:

| Log file | N = 0 | N = 1 | N ≥ 2 |
|---|---|---|---|
| `daemon` | 17 | 28,711 | 0 |
| `daemon.2026-12-06T14-22-40` | 213 | 122,005 | 0 |
| `daemon.2026-12-05T17-52-32` | 1,600 | 155,149 | 0 |
| `daemon.2026-12-04T17-27-42` | 0 | 14,095 | 0 |

The durable host registry agrees. `~/.tddy/hosts/known-hosts.json` holds `LT-R1VXTH2V6H` and
`mantas-udoo-ros` only. A discovered peer is recorded there on every registry snapshot
(`CommonRoomPeerRegistry::record_snapshot`), so rpi-5 was never discovered at all.

### 5. The Mac daemon's side is configured correctly

`~/.tddy/desktop.yaml` (secrets not read out): `livekit.url: wss://livekit.indrasius.lt:7883/`,
`livekit.common_room: tddy-lobby`. At startup it logs
`14:22:41.292 … LiveKit common-room peer discovery configured (room "tddy-lobby")` and
`14:22:44.204 … common_room_discovery: LiveKit connected room=tddy-lobby identity=LT-R1VXTH2V6H`.

### 6. qape-hq has no rpi-5 state

Nothing under `~/Code/qape-hq` names rpi-5 (`grep -ril 'rpi-5|rpi5|raspberry'`, excluding
`node_modules`, `.git` and `.venv`). It has no tddy daemon YAML; its `.tddy` directories (one per
worktree) hold only hooks, and `tmp/tc-roster.log` and `tmp/tc-tc.log` are unrelated Nx output.

### 7. rpi-5 itself could not be inspected

`rpi-5.local` resolves over mDNS on the LAN. The Mac has no SSH host key for it and no
`~/.ssh/config` entry. Accepting a new host key would change local state, so nothing was read from
rpi-5's own log or config.

## How the code produces exactly this

1. **Two participants per daemon.** A daemon joins the common room twice: its **discovery**
   participant under its bare instance id, which publishes the advertisement JSON as metadata
   (`livekit_peer_discovery.rs` `common_room_discovery_cycle`), and its **RPC** participant under
   `daemon-<instance id>` (`tddy_daemon_kernel::peer_forwarding::daemon_rpc_identity`), which
   serves the RPC roster.
2. **Only the discovery participant can make a daemon eligible.** `peer_daemon_from_participant_fields`
   (`packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs:599`) refuses any identity that
   `tddy_service::may_be_daemon_discovery_identity` rejects
   (`packages/tddy-service/src/participant_identity.rs:79`). `daemon-` is a reserved non-daemon
   prefix, deliberately: discovery reads signing keys from advertisements and must never take one
   from a client-mintable identity. So `daemon-rpi-5` is always skipped, by design.
3. **Discovery is decided once, at startup.** `runtime/identity.rs:129` resolves
   `CommonRoomTarget::from_livekit(config.livekit)` once. With no complete block (`url`, `api_key`,
   `api_secret`, `common_room`, `enabled`), `common_room_peers` is `None`, `join_peer_discovery`
   (`runtime/mount.rs:284`) builds no `PeerDiscoveryHandles`, and the connector's `peer_discovery`
   is `None`.
4. **A runtime LiveKit edit joins the room without discovery.** `UpdateConfig`
   (`daemon_config_service.rs:180`) calls `common_room.reconfigure(livekit)` when the room changed.
   `DaemonCommonRoomConnector::connect` (`common_room_supervisor.rs:312`) then serves the RPC
   participant, but with `peer_discovery == None` it only logs:

   ```
   // TODO: peer discovery is assembled at startup and only when the daemon starts with
   // a joinable common room, so a daemon that gains one at runtime serves its roster
   // on the room without discovering the other daemons in it until it is restarted.
   warn: "serving the RPC roster on common room {room} with no peer discovery: this daemon
          assembled none at startup. Restart it to discover the other daemons in the room."
   ```

   The TODO speaks of the daemon not discovering *others*. The worse half, shown here, is that
   **others cannot discover it**, because its advertisement is never published.
5. **The operator is told nothing is needed.** `daemon_settings.rs` `restart_required` names no
   LiveKit field. The test `names_nothing_as_restart_required_when_only_livekit_changes`
   (`daemon_settings.rs:572`) pins that, so the settings page reports success with no restart
   prompt.
6. **The ordinary install path hits this.** `./install --desktop` renders a config with `livekit:`
   unset, so the app opens on its settings (see `2026-09-18-desktop-install-configures-no-identity.md`).
   Any daemon set up that way, by entering LiveKit in settings, ends up like rpi-5 until it restarts.

Side effect of the same gate: `runtime/identity.rs:166` builds the session-token **key directory**
from `common_room_peers`. A daemon in this state therefore also cannot verify tokens minted by its
peers, even after it is in the room.

## Hypotheses checked

| Question | Answer | Evidence |
|---|---|---|
| Is rpi-5's daemon running? | **Yes** at 2026-12-06 11:35:50, since its RPC participant joined. Whether it is up *now* cannot be seen from the Mac: participants already in the room raise no event when the Mac rejoins (14:22:44), and `daemon-*` never counts toward the registry. | §1, §4 |
| Same LiveKit URL? | **Yes.** It reached the same server the Mac is connected to. | §1 |
| Same keys? | **Yes.** The server admitted the token rpi-5 minted for itself into `tddy-lobby`. A wrong key pair is refused at join. | §1 |
| Same room name? | **Yes.** The Mac's discovery task saw it in `tddy-lobby`. | §1 |
| Matching project or user? | **Not reached.** Project and user matching runs per daemon *after* it is eligible (`peer_project_entries`). rpi-5 never enters the registry, so no project filter ever sees it. | code §2 |
| Version or capability filter? | **None exists.** `parse_peer_daemon_json` (`livekit_peer_discovery.rs:300`) requires only a non-empty `instance_id` and `label`; `sandboxed_codebase` and the signing key are optional. There is no version gate. rpi-5 was dropped before metadata parsing, by the identity rule. | code §2 |
| Older rpi-5 build? | **Unlikely.** The bare-id discovery identity dates from #177 (2026-04-12), and the reserved `daemon-` prefix rule from #508 (2026-09-23). An older build would still join under its bare id. | `git log -S` |
| Discovery connect failing on rpi-5 (ICE, `DuplicateIdentity`)? | **Possible but less likely.** Discovery and the RPC participant connect with the same URL, keys, room and ICE policy from the same `connect()` call, and the RPC one worked. A `DuplicateIdentity` fight would show bare `rpi-5` joining and leaving on the Mac, which it never did. | §3 |

**To confirm on rpi-5** (read-only): grep its daemon log for
`serving the RPC roster on common room` (confirms this root cause) versus
`common_room_discovery_cycle ended` or `LiveKit peer discovery configured` (would point to a
connect failure instead). Also check whether its config file's mtime is later than the daemon's
start time.

## Fix options

**Immediate workaround (operator):** restart rpi-5's daemon. With the `livekit:` block now in its
config file, startup builds discovery and the bare `rpi-5` participant joins and advertises.

**Code fixes**, from smallest to most complete:

1. **Say "restart required".** Have `restart_required` name `livekit` whenever a change makes the
   common room joinable on a daemon that started without discovery (none → some). The settings page
   then tells the operator. Cheap, and stops the silent state, but keeps the restart.
2. **Promote the warning to operator-visible status.** Report the "no peer discovery" condition
   through the LiveKit `IntegrationReporter` (for example `Misconfigured` / "restart to be
   discoverable"), so the settings page and the hosts screen show it instead of only a log line.
   Pairs well with option 1.
3. **Build discovery lazily (the real fix; resolves the TODO).** Always construct the
   `CommonRoomPeerRegistry`, room slot and key directory at startup, even with no room configured,
   and let `DaemonCommonRoomConnector::connect` spawn `spawn_common_room_discovery_loop` whenever a
   target appears. The startup and runtime paths then behave the same. This touches
   `runtime/identity.rs`, `runtime/mount.rs` and `runtime/mount_host.rs`: the eligible-daemon
   source and key directory must exist whether or not a room is configured, and must tolerate an
   empty room slot (they already do between reconnects). Most of the work belongs in
   `tddy-daemon-livekit`. `tddy-daemon` should only gain the wiring.
4. **Defence in depth (optional):** when a `daemon-<id>` RPC participant is present with no
   matching bare `<id>` advertiser, have the observing daemon log it once at WARN ("peer `<id>`
   serves RPC in the room but publishes no advertisement — restart it"). This must **not** make the
   peer eligible: the identity rule exists so signing keys are never read from a `daemon-*`
   identity.

Minor, found along the way: `common_room_changed` (`daemon_settings.rs:150`) compares `enabled`,
`url`, `common_room` and `ice_gathering` only. An `api_key`- or `api_secret`-only edit is written to
the file but neither reconnects the room nor is reported as needing a restart.
