# LiveKit common-room peer discovery and host selection

**Status:** Current  
**Product area:** Daemon, Web (Connection screen)

## Summary

When **`livekit.enabled`** is `true` and **`livekit.common_room`** is set together with valid LiveKit URL, API key, and API secret, each **`tddy-daemon`** joins that shared room as a participant, publishes a small JSON advertisement on local participant metadata (`instance_id`, `label`, and the key id and public key it signs session tokens with), and observes other participants. Every daemon advertises — the signing key is loaded with or without a `github:` block, so a headless daemon (no GitHub sign-in configured) is a full peer: listed as eligible, receiving forwarded sessions, serving its own roster. **ListEligibleDaemons** returns exactly one row with **`is_local: true`** for the answering daemon plus one row per discovered peer (**`is_local: false`**), ordered with the local row first and stable ordering among peers. **StartSession** accepts a **`daemon_instance_id`** that matches the local instance (local spawn) or a currently listed peer (request forwarded over the LiveKit data-channel **tddy-rpc** bridge to that peer’s **ConnectionService**). Unknown or stale ids yield a clear gRPC error (**`FAILED_PRECONDITION`** or related); there is no silent fallback to the local host.

## Configuration

| YAML / setting | Role |
|----------------|------|
| `livekit.enabled` | Whether this daemon joins the common room at all. **Defaults to `false`**, so discovery is opt-in: a complete block with no `enabled: true` names a room the daemon stays out of. Switching it off preserves the credentials below, so it is not the same as deleting them. |
| `livekit.url`, `livekit.api_key`, `livekit.api_secret` | LiveKit project access; required for discovery and forwarding. |
| `livekit.common_room` | Non-empty room name shared by all daemons that should see each other. When unset or blank, the daemon lists only the local eligible row and does not join a discovery room. |
| `peer_forward_timeout_secs` | How long a daemon waits for a peer to answer a forwarded unary RPC, or to open a forwarded server stream, before failing with `DEADLINE_EXCEEDED`. The error names the call, the daemon and the seconds waited: *forwarding `<service>/<method>` to daemon `<peer>`: no answer within N s* — it blames the daemon that was asked, and claims nothing about why it was silent. Minimum 1; **default 30**. The idle wait between frames of a forwarded stream is fixed at 30 s and is not part of this setting. |
| `daemon_instance_id` | Optional stable id for this process; default derives from the hostname. Must be distinct per physical daemon when multiple hosts share a room. |

**Peer-forward deadline.** A peer that is in the room but silent is the case the deadline exists for, so a forward always has one. An operator on a fleet with fast links can shorten it and one on a slow link can lengthen it; a daemon with no `peer_forward_timeout_secs` waits 30 s. A peer that has left the room is refused immediately rather than waited out. The kernel mechanics are in [`daemon-kernel.md`](../../../packages/tddy-daemon-kernel/docs/daemon-kernel.md#peer_forward_timeout_secs-and-commonroom--how-long-a-forward-to-a-peer-waits).

**Forwarding transport.** A forward to a peer is carried by the LiveKit integration behind a
`PeerForwarder` port, and the daemon's core keeps the deadline and the errors. A daemon with no
transport wired reports no peer connected and refuses a forward as `FAILED_PRECONDITION`, the same
answer a daemon whose common room is down gives. **Elapsed deadlines reach the watcher.** When the
core's forward deadline expires on a unary call or on opening a stream, the core reports the elapsed
deadline to the forwarder with the `DEADLINE_EXCEEDED` status the caller receives, and the LiveKit
forwarder records the peer as unanswered for the codebase-connection watcher. The typed forwards (session start and delete,
execute-tool, project mutations, staged attachments, host-document reads) and the routing of an
addressed request to its owning daemon are part of that core too, so the RPC services that forward
name no LiveKit crate.

Spawned sessions continue to use **`livekit.common_room`** for collaboration when configured; per-session LiveKit identities follow existing **`livekit_server_identity_for_session`** rules.

## Trust model

Membership in the configured LiveKit room (same project credentials and **`common_room` name) defines the peer group. Any participant that can join may appear in **ListEligibleDaemons** and receive a forwarded **StartSession** carrying the full RPC body, including **`session_token`**. Operators rely on a private LiveKit project, restricted network access, and trusted hosts—there is no separate cryptographic attestation that a participant runs **`tddy-daemon`**. For **session tokens** specifically there is one: a forwarded token is verified against the public key its signing daemon advertises, so a peer cannot present a token another daemon did not sign.

**A forwarded call acts for a user only through a verifiable token, mapped by the receiver.** A peer forwarding a call that acts for a user forwards a session token the receiver can verify — the caller's own, never a token or identity of the forwarding daemon's own making. The receiving daemon verifies it against the signer's advertised key and resolves the OS user from that token's login through **its own `users.yaml`**; an unmapped login is refused `permission_denied`, naming `users.yaml`, and an empty mapping admits nobody. There is no default OS user and no fallback: room membership never selects an OS user, so a host runs sessions only for logins its operator listed.

**Calls that authenticate a daemon by its room transport are unchanged.** Session admission, agent token renewal from a peer, the notification relay and question answers stay under room-membership trust; they act for the daemon, not for a user, and never select an OS user.

**Who may be taken for a daemon.** A peer's advertisement is self-declared metadata, and it carries the public key that peer signs session tokens with — every daemon verifies the peer's tokens against it. So discovery reads an advertisement only from an identity **no client-facing mint hands out**: browser (`web-…`, `browser-…`), coder/session (`server…`, `daemon-…`), split-agent (`split-agent-…`), remote-git (`remote-git-…`) and screen-share bridge (`screenshare-host-…`) participants are never daemons, whatever they publish, and `token.TokenService` refuses to mint any identity outside those prefixes. Both sides read one rule (`tddy_service::may_be_daemon_discovery_identity`), so an advertised key is only ever believed from an identity a daemon minted for itself — a signed-in web user cannot join the common room under a bare id, advertise a keypair of its own and forge tokens for another login. A participant holding the LiveKit API secret can still join under any identity; that credential stays with operators and the processes a daemon spawns.

**Every daemon in the room is a signer the fleet trusts.** With the key unconditional, the signer population is every daemon in the room — a compromised headless host can mint a token for any login, which is already true of every daemon with `github:`; its mints are limited to its local socket (a uid mapped in its own `users.yaml`) and agent credentials derived from an already-verified caller token. More advertised keys also raise the weight of the revocation gap below.

**Key ids are content-addressed.** When several participants advertise one key id, the verifier keeps the one whose key hashes to it, so a re-advertised id cannot shadow the genuine key; and a key once learned is remembered across a reconnect (an id names exactly one key, forever), so peers' tokens keep verifying while the roster is momentarily empty. An advertisement whose key does not hash to the id it is advertised under is refused, never cached.

**Revocation costs a restart.** A learned key is never evicted for the life of the verifying daemon. A peer that leaves the room, a host an operator removes, or a key known to be compromised keeps having **newly minted** tokens accepted by every daemon that once learned its key, until each of those daemons restarts. There is no expiry on learned keys and no revocation list.

**This trust model is unchanged for everything above.** [Journaled credential propagation](credential-sync.md) adds a second, independent gate for credentials specifically — a configured group secret, required alongside this section's signature check — because handing out a person's GitHub credential to anything holding the room's LiveKit credentials is not acceptable the way forwarding a session start is. `ListEligibleDaemons` and `StartSession` forwarding read exactly the trust model stated here, with no retrofit.

## Eligible daemon rows

- **Local row:** **`instance_id`** from config/default, **`label`** identifies this daemon, **`is_local: true`**.
- **Remote rows:** Parsed from peer metadata JSON; a participant with no valid advertisement is not a peer (there is no identity fallback), and one under a non-daemon identity prefix is not a peer even with one.
- **Duplicates:** The list contains at most one row per **`instance_id`**; the local id is never duplicated as a remote row.
- **Disconnects:** The registry refreshes on participant events and on a short periodic resync so disconnected peers drop out within a bounded window after LiveKit signals leave.
- **Resync tick:** The periodic resync runs on a 500 ms tick that skips missed ticks (`MissedTickBehavior::Skip`): a stall of the sync branch — it awaits `set_metadata`, up to the SDK's 5 s request timeout — is followed by one sync, never by a replay of every missed tick.
- **Announcements:** A codebase-connection announcement waits at most 250 ms (`CodebaseConnectionWatcher::OFFER_WAIT`) for its notification subscribers; delivery finishes in order on the watcher's own delivery thread, so a subscriber delivering over a slow network does not hold the discovery tick.

## StartSession routing

- Empty **`daemon_instance_id`** or a value equal to this daemon’s instance id → local spawn (existing path).
- Value matching a remote eligible **`instance_id`** → unary **StartSession** over **tddy-rpc** to that peer identity; the response (**`livekit_room`**, **`livekit_url`**, **`livekit_server_identity`**, etc.) reflects the peer’s session.
- Value not in the current eligible set → error with an actionable message (not **`UNIMPLEMENTED`** for “unknown peer” semantics).

**ResumeSession**, **ConnectSession**, **DeleteSession**, and **SignalSession** remain owned by the daemon that holds the session; cross-daemon misuse continues to fail with explicit ownership errors.

## Web client

After sign-in, **ConnectionScreen** loads **ListEligibleDaemons** with tools and projects. The Host dropdown lists eligible rows with the **local** daemon first, then peers sorted by **`instance_id`**. The selected **`daemon_instance_id`** is sent on **StartSession**.

## Metrics

The discovery loop feeds the daemon's registry what the 2026-12-04 incident could only be recovered
from logs for: every reconnect phase the SDK reports is counted as
`tddy_livekit_reconnects_total{room="common",phase}`, each join attempt — the connect that starts a
cycle and the RPC participant's rejoin loop — as `tddy_livekit_joins_total{room,result}`, and every
advertisement `set_metadata` round that overruns its budget as
`tddy_livekit_set_metadata_timeouts_total{room}`. `room` is the kind (`common`), never the room
name; see [daemon-settings § Prometheus metrics](daemon-settings.md#prometheus-metrics).

## RPC participant availability

The daemon's RPC participant serves every peer in the room from one loop. When a peer leaves, the daemon releases what it held for that peer without pausing its handling of the others, even if one of that peer's calls is stuck: the release is bounded at 5 s, a call that cannot be stopped is left running and logged by its service and method, and a peer that reconnects keeps the calls it opens afterwards. A loop that has held one event longer than 10 s is logged with the event kind, how long it has been held and how many events are queued behind it; an idle room logs nothing.

## Operator and CI notes

- **`TDDY_PROJECTS_DIR`:** test-only override for **`projects_path_for_user`**; see **`packages/tddy-session-lifecycle/src/user_sessions_path.rs`**. Avoid setting it globally across unrelated suites; tests such as **`multi_host_acceptance`** save/restore the prior value and use **`#[serial]`** where they share LiveKit.
- **LiveKit:** use the Docker testkit or set **`LIVEKIT_TESTKIT_WS_URL`** where documented; acceptance tests that share a room use **`#[serial]`** or equivalent isolation. Rust module overview: **`packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs`** (top-level **`//!`** section), and the crate page **[`livekit-service.md`](../../../packages/tddy-daemon-livekit/docs/livekit-service.md)**.

## Related documentation

- [The identity boundary and the LiveKit service](auth-livekit-services.md) — the crate this subsystem lives in, and what it may not reach
- [Codex OAuth relay — operator loopback tunnel](codex-oauth-relay.md#operator-loopback-tunnel-tddy-daemon)
- [Web terminal — eligible daemons and host selection](../web/web-terminal.md#eligible-daemons-and-host-selection)
- [Project concept — `host_repo_paths`](project-concept.md)
- [Daemon changelog](changelog/)
- [Web changelog](../web/changelog/)
