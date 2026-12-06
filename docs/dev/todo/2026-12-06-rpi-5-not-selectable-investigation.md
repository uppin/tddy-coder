# 2026-12-06 — rpi-5 is in the common room but never becomes an eligible daemon

**Category:** Known defect (investigation)
**Source:** Operator report: host `rpi-5` is missing from the new-session host picker and the
eligible-daemon roster. Read-only investigation of the Mac daemon (`LT-R1VXTH2V6H`, Tddy Desktop)
logs and state under `~/.tddy`, rpi-5's `/etc/tddy` and `/var/log/tddy-daemon` (over SSH),
`~/Code/qape-hq`, and this repository's discovery code.

## Summary

rpi-5's daemon **is running and does reach the common room**: same LiveKit server, same API key
pair (the server admitted its self-minted token), same room `tddy-lobby`. But it joined **only as its
RPC participant `daemon-rpi-5`**. Its **discovery participant**, the bare identity `rpi-5` that
publishes the daemon advertisement, is never started. The eligible list is built only from
advertisements on bare-id participants, so rpi-5 is never listed. Every view built on that list (host
picker, roster, peer routing, project fan-out) leaves it out.

**Root cause (confirmed on rpi-5).** `/etc/tddy/daemon.yaml` on rpi-5 has **no `github:` block**:
the template's example block is still commented out, and `/etc/tddy/users.yaml` is `[]`. With no
`github:` block the daemon has no signing key, so `BuildContext::mount_session_services`
(`packages/tddy-daemon/src/runtime/mount.rs:117`) returns early. That function is where **peer
discovery** is assembled, together with every session service. The common-room supervisor is built
elsewhere and does not depend on auth, so it still joins `tddy-lobby` and serves the RPC roster as
`daemon-rpi-5`. It logs one WARN with the wrong reason, "assembled none at startup. Restart it", and
restarting does not help.

Not the cause: the LiveKit URL, keys or room name; version or capability checks (none exist);
project or user matching. See [Hypotheses checked](#hypotheses-checked).

## Evidence

### 1. rpi-5's config: complete `livekit:` block, no `github:` block

On `rpi-5` (`/etc/tddy`, read over SSH; secrets redacted):

```
-rw-r--r--  1 root root 11065 Dec  6 11:35 daemon.yaml      # mtime 2026-12-06 11:35:47.420 +0200
-rw-r--r--  1 root root  7882 Dec  6 00:20 supervisor.yaml
-rw-r--r--  1 root root     3 Dec  6 00:20 users.yaml       # contents: []
```

Top-level keys in `daemon.yaml` are `log`, `listen`, `web_bundle_path`, `auth_storage`, `local`,
`livekit`, `telegram` and `allowed_tools`. There is **no** `github` key. The template's example block
is still commented out (`107:# github:`, with placeholder `redirect_uri:
"https://your-host:8899/auth/callback"`). The `livekit:` block is complete and matches the Mac:

```yaml
livekit:
  enabled: true
  url: wss://livekit.indrasius.lt:7883
  api_key: <redacted>
  api_secret: <redacted>
  public_url: wss://livekit.indrasius.lt:7883
  common_room: tddy-lobby
```

No `daemon_instance_id` is set, so the instance id is the hostname, `rpi-5`.

### 2. rpi-5's daemon started with that config and skipped discovery at startup

Processes (`ps -eo pid,lstart,args`): `tddy-supervisor` pid 2913 and `tddy-daemon -c
/etc/tddy/daemon.yaml` pid 2921, both started `Sun Dec 6 11:35:47 2026`. The config file is
0.4 s older than the daemon, so this is not a common room gained at runtime.

`/var/log/tddy-daemon/daemon`:

```
11:35:47.865 [INFO] [tddy_daemon] tddy-daemon loaded config from /etc/tddy/daemon.yaml
11:35:47.866 [WARN] [tddy_daemon::auth] serving token.TokenService with no way to verify a session token — every call will be refused. Configure `github:` to make it usable.
11:35:47.871 [WARN] [tddy_daemon::auth] serving daemon_config.DaemonConfigService with no way to verify a session token — every call will be refused. Configure `github:` to make it usable.
11:35:47.894 [INFO] [tddy_daemon] tddy-daemon listening on 0.0.0.0:8899
11:35:47.895 [INFO] [tddy_daemon::common_room] joining common room tddy-lobby at wss://livekit.indrasius.lt:7883
11:35:47.895 [WARN] [tddy_daemon::common_room] serving the RPC roster on common room tddy-lobby with no peer discovery: this daemon assembled none at startup. Restart it to discover the other daemons in the room.
11:35:48.384 [INFO] [tddy_livekit::participant] [echo_server] LiveKitParticipant connected (reconnect), identity=ParticipantIdentity("daemon-rpi-5")
11:35:48.384 [INFO] [tddy_livekit::participant::serve] [LiveKit] Connected (24 remote participant(s) with tracks)
```

There is no `LiveKit common-room peer discovery configured` line and no `common_room_discovery:` line
anywhere in the log (1,011 lines as of 18:38). The two earlier runs that minute
(`daemon.2026-12-06T11-35-05`, `daemon.2026-12-06T11-35-47`) predate the `livekit:` block: each
logged `no joinable common room is configured — this daemon stays disconnected`. That fits a
provisioning sequence that installed the template, then filled in `livekit:` and `telegram:` and
restarted, but never filled in `github:`.

### 3. The Mac saw rpi-5 join as `daemon-rpi-5` only

From `~/.tddy/logs/daemon.2026-12-06T14-22-40` (the Mac daemon's log for 2026-12-05 17:52 →
2026-12-06 14:22). These are the only `rpi` lines in any Mac daemon or webrtc log:

```
11:35:50.156 [INFO] [tddy_livekit::participant::serve] [LiveKit] ParticipantConnected ParticipantIdentity("daemon-rpi-5")
11:35:50.184 [INFO] [tddy_daemon_livekit::livekit_peer_discovery] common_room_discovery: ParticipantConnected identity=ParticipantIdentity("daemon-rpi-5")
11:35:50.186 [INFO] [tddy_daemon_livekit::livekit_peer_discovery] CommonRoomPeerRegistry: synced 1 remote daemon(s) from LiveKit room snapshot
11:58:18.533 [INFO] [tddy_host_service::peer_routing] ExecuteTool: rejected daemon routing: unknown or not connected daemon_instance_id "rpi-5": peer is not in the current eligible daemon list (configure livekit.common_room and ensure the peer is in the same LiveKit room)
```

The registry count stays at **1** (the udoo, `mantas-udoo-ros`) straight after rpi-5 joins.

### 4. A healthy peer shows both identities; rpi-5 shows one

Distinct `common_room_discovery` participant identities per Mac log file (session suffixes and
browser ids collapsed):

| Log file | `mantas-udoo-ros` (bare, discovery) | `daemon-mantas-udoo-ros` (RPC) | `rpi-5` (bare, discovery) | `daemon-rpi-5` (RPC) |
|---|---|---|---|---|
| `daemon` (2026-12-06 14:22 → now) | 4 | 2 | **0** | 0 |
| `daemon.2026-12-06T14-22-40` | 9 | 9 | **0** | **1** |
| `daemon.2026-12-05T17-52-32` | 7 | 7 | **0** | 0 |
| `daemon.2026-12-04T17-27-42` | 0 | 0 | **0** | 0 |

(Participants already in the room raise no event when the Mac rejoins, at 14:22:44. `daemon-rpi-5`
is very likely still in the room: the rpi-5 log shows no disconnect.)

### 5. rpi-5 was never registered on the Mac

`CommonRoomPeerRegistry: synced N remote daemon(s)` never exceeds 1 in any retained Mac log
(`daemon`: 17 × 0, 28,711 × 1; `daemon.2026-12-06T14-22-40`: 213 × 0, 122,005 × 1;
`daemon.2026-12-05T17-52-32`: 1,600 × 0, 155,149 × 1; `daemon.2026-12-04T17-27-42`: 14,095 × 1).
`~/.tddy/hosts/known-hosts.json`, which `CommonRoomPeerRegistry::record_snapshot` writes for every
discovered peer, holds only `LT-R1VXTH2V6H` and `mantas-udoo-ros`.

### 6. qape-hq has no rpi-5 state

Nothing under `~/Code/qape-hq` names rpi-5. It has no tddy daemon YAML; its `.tddy` directories
(one per worktree) hold only hooks.

### 7. Side finding: Telegram polling conflict on rpi-5

rpi-5's log repeats `An error from the update listener: Api(TerminatedByOtherGetUpdates)` from
11:35:52 onward. Another process, presumably another daemon with the same `telegram:` bot token, is
long-polling the same bot, and Telegram allows only one poller per bot. This is unrelated to
discovery, but it means rpi-5's Telegram control does not work reliably either.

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
   from a client-mintable identity.
3. **No `github:` means no signing key.** `runtime/identity.rs` loads the signing key only when
   `auth_config.github` is `Some`. `advertised_signing_key`, `session_tokens` and `user_resolver` are
   all `None` without it.
4. **Discovery is mounted with the session services, behind auth.**
   `BuildContext::mount_session_services` (`runtime/mount.rs:117`) begins:

   ```rust
   let (Some(user_resolver), Some(session_tokens), Some(advertised_signing_key)) = (...) else {
       return Ok(());
   };
   ...
   let livekit_discovery = self.join_peer_discovery(&config_arc, advertised_signing_key);
   ```

   So `join_peer_discovery` (`runtime/mount.rs:284`) is never called, and `PeerDiscoveryHandles`
   is never built.
5. **The RPC participant joins regardless.** The common-room supervisor
   (`DaemonCommonRoomConnector`, built in `runtime/build_context.rs:199`) does not depend on auth.
   `connect` (`common_room_supervisor.rs:312`) sees `peer_discovery == None` and only warns. The
   warning and its TODO assume one cause, a room gained at runtime, so they tell the operator to
   restart. That is wrong for this cause:

   ```
   // TODO: peer discovery is assembled at startup and only when the daemon starts with
   // a joinable common room, so a daemon that gains one at runtime serves its roster
   // on the room without discovering the other daemons in it until it is restarted.
   ```

6. **Making it discoverable would not be enough.** Without `github:`, rpi-5 has no session-token
   verifier: `TokenService` and `DaemonConfigService` refuse every call (rpi-5's own WARN lines), and
   no session services are mounted. A peer forwarding `StartSession` to it would be refused. The
   operator fix is configuration, not discovery alone.

A second, still-real path to the same symptom: a daemon that *does* have `github:` but starts with
no `livekit:` block, and gains it through `UpdateConfig` (the settings page), also joins with no
discovery. `UpdateConfig` reports `restart_required: []` for a LiveKit-only change (pinned by
`daemon_settings.rs:572` `names_nothing_as_restart_required_when_only_livekit_changes`). That is not
what happened to rpi-5.

## Hypotheses checked

| Question | Answer | Evidence |
|---|---|---|
| Is rpi-5's daemon running? | **Yes.** `tddy-daemon` pid 2921, up since 11:35:47; `tddy-supervisor` active. | §2 |
| Same LiveKit URL? | **Yes.** `wss://livekit.indrasius.lt:7883` on both, and the join succeeded. | §1, §2 |
| Same keys? | **Yes.** The server admitted the token rpi-5 minted for itself into `tddy-lobby`. A wrong key pair is refused at join. | §2, §3 |
| Same room name? | **Yes.** `tddy-lobby`; the Mac's discovery task saw `daemon-rpi-5` in it. | §1, §3 |
| Matching project or user? | **Not reached for discovery**, since project matching runs only after a daemon is eligible. Separately, rpi-5 has no users (`users.yaml: []`) and no auth, so it could not admit a session even if listed. | §1, code §6 |
| Version or capability filter? | **None exists.** `parse_peer_daemon_json` (`livekit_peer_discovery.rs:300`) requires only a non-empty `instance_id` and `label`. rpi-5 publishes no advertisement at all. | code §2, §4 |
| Common room gained at runtime? | **No.** The config predates the daemon start by 0.4 s, and the first log lines show the room joined at startup. | §2 |
| Discovery connect failure (ICE, `DuplicateIdentity`)? | **No.** Discovery was never attempted: no `common_room_discovery:` line in rpi-5's log. | §2 |

## Fix options

**Operator fix (rpi-5):** in `/etc/tddy/daemon.yaml`, configure a `github:` block (the same GitHub
OAuth app the other daemons use, with a `redirect_uri` that is reachable for rpi-5) and enrol the
operator in `users.yaml`, then restart `tddy-supervisor`. Expect to see `LiveKit common-room peer
discovery configured (room "tddy-lobby")` at startup, and `rpi-5` (bare) joining on the Mac. Also
give rpi-5 its own Telegram bot token, or drop its `telegram:` block, to end the
`TerminatedByOtherGetUpdates` fight (§7).

**Code fixes**, from smallest to most complete:

1. **Tell the truth in the warning.** In `DaemonCommonRoomConnector::connect`, the
   "no peer discovery" WARN should name the actual reason. Pass the reason in with the absent
   handles: "no `github:` block — no signing identity, so this daemon is not discoverable and
   serves no sessions" versus "the common room was configured after startup — restart". Today it
   always says "restart", which does nothing for a daemon with no auth.
2. **Don't join the room half-way.** If a daemon has no session auth, the supervisor should not
   serve the RPC roster in the common room either, or should report the LiveKit integration as
   `Misconfigured` through the `IntegrationReporter` (shown on the settings page and hosts screen).
   A daemon peers can see in the room but cannot route to is the confusing state here.
3. **Fail fast at startup** for a config that sets `livekit.common_room` but no `github:`, since
   that daemon can never be a usable peer. Optional, and arguably too strict for a headless
   relay-only daemon. Needs an operator decision.
4. **Close the runtime-reconfigure path too** (the TODO in `common_room_supervisor.rs:333`): always
   construct the peer registry and room slot, and let `connect` spawn discovery whenever a target
   appears and session auth exists. Or, at minimum, report `livekit` in `restart_required` when the
   room becomes joinable on a daemon that started without one.

Minor, found along the way: `common_room_changed` (`daemon_settings.rs:150`) compares `enabled`,
`url`, `common_room` and `ice_gathering` only. An `api_key`- or `api_secret`-only edit is written to
the file but neither reconnects the room nor is reported as needing a restart.
