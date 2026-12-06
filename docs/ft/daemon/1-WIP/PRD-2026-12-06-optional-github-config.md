# Optional `github:` config for headless daemons — PRD

**Date**: 2026-12-06
**PRD Type**: Requirement Update

## Affected Features

- **Primary Feature**: [Cross-daemon session authentication](../session-auth.md): the signing key
  is loaded and advertised on every daemon, not only on one with a `github:` block. Only GitHub
  sign-in is optional.
- **Related Feature**: [LiveKit peer discovery](../livekit-peer-discovery.md): a daemon with no
  `github:` block is discovered and receives forwarded calls. The trust model gains the rules below.
- **Related Feature**: [Daemon settings](../daemon-settings.md): the settings service admits only a
  login mapped in `users.yaml`, and the integration board reports GitHub sign-in's state.
- **Related Feature**: [GitHub identity](../github-identity.md): what `github:` turns on, stated as
  sign-in, the credential vault and the surfaces built on it.

## Summary

A daemon starts and serves sessions with **no `github:` block**. It loads its own per-daemon Ed25519
signing key, advertises it on the common room, joins peer discovery and mounts every session service
that needs no GitHub identity. A peer forwards a session start to it carrying the caller's verifiable
token. The headless daemon verifies that token against the signer's advertised key and resolves the
OS user through its own `users.yaml`. Only what truly needs GitHub is off, and each such surface says
so: web sign-in (both flows), the credential vault and what reads it, and first-login enrolment.

## Background

Host `rpi-5` (a headless Raspberry Pi) is in the common room but never becomes an eligible daemon.
Its `daemon.yaml` has a complete `livekit:` block and no `github:` block. With no `github:` block the
runtime loads no signing key, so `BuildContext::mount_session_services` returns early. Peer
discovery, the session host and every session service are skipped, while the common-room supervisor
still joins as `daemon-rpi-5` and logs a misleading "restart it" warning. See the investigation on
PR #1171 (`docs/dev/todo/2026-12-06-rpi-5-not-selectable-investigation.md` on branch
`investigate/rpi-5-not-selectable`).

The key that gate withholds was never GitHub's. Each daemon generates its own keypair on first boot
(`signing_key.pem`, mode `0600`). `github:` was only the condition for loading it, on the reasoning
that a daemon with no sign-in has nobody to authenticate. A headless host does have somebody: the
operators whose sessions its peers forward to it, and the coding agents it runs for them.

## Proposed Changes

### What's Changing

1. **Signing identity is unconditional** *(operator decision, 2026-12-06)*. Every daemon loads, or
   generates on first boot, the same per-daemon key it uses today. It signs and verifies session
   tokens with it, and advertises its public half on the common room whenever it joins one, with or
   without a `github:` block. Key location, format, key id and the never-regenerate rule are
   unchanged.
2. **Session services mount without `github:`.** The session host, peer discovery, the session,
   family, host, model, remote, action, VM, screen-sharing and accounts entries, the local socket
   and the local-token mint all mount on any daemon that can resolve a session token. With the key
   always present, that is every daemon.
3. **Forwarded calls carry a verifiable token, and the receiver maps it** *(operator decision,
   2026-12-06)*. A daemon forwarding a call that acts for a user forwards a session token the
   receiver can verify: the caller's own, as today, never a token or identity of the forwarding
   daemon's own making. The receiving daemon verifies it against the signer's advertised key and
   resolves the OS user from that token's login through **its own `users.yaml`**. An unmapped login
   is refused `permission_denied`, naming `users.yaml`. There is no default OS user and no fallback.
4. **The settings and room-token gates require a mapped login** *(operator decision, 2026-12-06,
   every daemon)*. `daemon_config.DaemonConfigService` and `token.TokenService` admit a caller only
   when the token verifies **and** its login is mapped in `users.yaml`, like every other gated RPC.
   Today a valid token alone is enough, so any login any peer vouches for can read and rewrite a
   daemon's configuration, LiveKit secret included.
5. **Only GitHub sign-in and what it feeds are off without `github:`**, and each says so once at
   startup at `info`, naming `github:`:
   - `auth.AuthService` is not registered. The dashboard is told no `auth_flow` and offers no
     sign-in (existing behaviour of an absent `auth_flow`).
   - No credential vault is opened. PR status reads *unavailable* with that reason. Coder
     credentials and `#keyring` sync have nothing to publish.
   - No first-login enrolment.
   - The integration status board gains a **GitHub sign-in** entry: `Disabled` with no `github:`
     block, `Connected` when a provider is registered, `Misconfigured` for a block that names
     neither `stub` nor `client_id`. The settings page and hosts screen already render the board.
6. **The "no peer discovery" warning names its real cause.** With the key unconditional, the only
   remaining cause is a common room gained at runtime, and the warning says exactly that.

### What's Staying the Same

- The token format (`v2`), the access and refresh kinds and lifetimes, `kid` derivation, the key file
  location and its guards.
- `users.yaml` ownership, location, supervisor handling and the absence of a default arm.
- The discovery identity rule (`may_be_daemon_discovery_identity`) and content-addressed key ids.
- A daemon **with** `github:` behaves exactly as today, apart from the tightened settings and
  room-token gates (item 4).
- Calls that authenticate a daemon by its room transport rather than a user token, such as session
  admission, agent token renewal from a peer, the notification relay and question answers. They are
  unchanged and stay under the existing room-membership trust.

## Threat model

| # | Threat | Before | After | Mitigation / residual risk |
|---|---|---|---|---|
| T1 | A daemon with no GitHub sign-in **mints tokens the fleet accepts** | impossible: it had no key | possible: its key is advertised like every daemon's | **Accepted** *(operator, item 1)*. Its mints are limited to the local socket (a uid mapped in its own `users.yaml`) and agent credentials derived from an already-verified caller token. It has no login flow. A **compromised** headless host can mint a token for any login, which is already true of every daemon with `github:`. The signer population grows to every daemon in the room. |
| T2 | A peer forwards a call **without** a user's token, or under its own identity, and the receiver acts for a user | — | refused | Item 3: user-acting calls are authenticated only by a verifiable session token, mapped through the **receiver's** `users.yaml`. Room membership never selects an OS user. |
| T3 | Any login a peer vouches for **rewrites a daemon's config** (LiveKit secret, common room) or mints room JWTs | possible on every daemon with `github:` | refused unless mapped | Item 4, on every daemon. Residual: every mapped login is a full operator of the settings service, unchanged. |
| T4 | A headless host **runs sessions for logins its operator never listed** | — | refused | Item 3, no default arm: an empty `users.yaml` admits nobody. rpi-5 needs its operator's login listed. |
| T5 | A **compromised or departed** peer's learned key keeps verifying | open ([TODO](../../../dev/todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md)) | open, with more keys in play | Unchanged. Revocation still costs a restart of each verifying daemon. More advertised keys raise this TODO's weight; it is recorded in the changeset, not fixed here. |
| T6 | A browser participant **advertises a forged key** under a bare id | refused | refused | Unchanged: the discovery identity rule, and `token.TokenService` never mints a bare id. |
| T7 | A holder of the **LiveKit API secret** joins under any identity and advertises a key | possible | possible | Unchanged and out of scope: that credential stays with operators. |
| T8 | The signing key file on a headless host is **readable by another account** | refused at startup | refused at startup | Unchanged: `0600` from creation, refused rather than repaired. A headless daemon now creates the key, so `auth_storage` / `<tddy_data_dir>/auth` must be writable by it. Startup fails naming the setting otherwise. |

## Impact Analysis

### Technical Impact

- `tddy-daemon-auth`: a session-identity builder independent of `github:` (signer, verifier,
  resolver, local-token entry, room-token entry), and GitHub sign-in built on top of it. A mapped-login
  authenticator for the two token-only gates.
- `tddy-daemon` (wiring only): `Keys::resolve` loads the key unconditionally,
  `mount_session_services` loses its early return, the GitHub board entry is wired, and
  `RuntimeOptions` takes an optional common-room connector (LiveKit by default).
- `tddy-daemon-livekit`: the connector seam, and the warning text.
- `tddy-room-testkit`: a hub-backed common-room connector for suites.
- No new external dependency.

### User Impact

- A headless host needs a `livekit:` block and a `users.yaml` listing the logins it serves. No GitHub
  OAuth app, `redirect_uri` or `client_secret` is needed.
- The first start after upgrading creates `signing_key.pem` on daemons that had no `github:` block.
- **Breaking for a fleet:** a login not in a daemon's `users.yaml` can no longer read or write that
  daemon's settings or mint room JWTs through it. Operators who used the settings page of a peer they
  are not mapped on must add their login to its `users.yaml`.

## Implementation Plan

1. Test seam: `RuntimeOptions::with_common_room_connector`, and a `RoomHub` connector in
   `tddy-room-testkit`.
2. Session identity split from GitHub sign-in in `tddy-daemon-auth`. The key loads unconditionally.
3. `mount_session_services` mounts on the session identity. GitHub-only surfaces are gated
   individually, with their startup lines and board entry.
4. Mapped-login gates on `DaemonConfigService` and `TokenService`.
5. The warning text names the real cause.
6. Acceptance tests (in-process and in-memory hub) and docs.

## Acceptance Criteria

- [ ] A daemon built from a config with no `github:` block mounts the session services and a session
      host ([session-auth](../session-auth.md)).
- [ ] It registers no `auth.AuthService`, and the integration board reports GitHub sign-in
      `Disabled`.
- [ ] It generates and keeps its signing key, and advertises that key's public half on the common
      room ([peer discovery](../livekit-peer-discovery.md)).
- [ ] A peer in the same in-memory common room lists it as an eligible daemon.
- [ ] A `StartSession` forwarded from that peer, carrying a token the peer minted for a login in the
      headless daemon's `users.yaml`, starts a session on the headless daemon.
- [ ] The same forward for a login absent from its `users.yaml` is refused `permission_denied`.
- [ ] A workspace session started in process with a token its own key minted (the local-socket
      path's signer) succeeds.
- [ ] `DaemonConfigService` and `TokenService` refuse a verified token whose login is not mapped, on
      daemons with and without `github:` ([daemon-settings](../daemon-settings.md)).
- [ ] A daemon with `github:` registers `auth.AuthService` and behaves as before.

## References

### Affected Features (Complete List)

- [session-auth.md](../session-auth.md): the key is unconditional. Forwarded tokens map through the
  receiver's `users.yaml`. Threat model.
- [livekit-peer-discovery.md](../livekit-peer-discovery.md): no-`github:` daemons are discoverable.
  Trust model additions.
- [daemon-settings.md](../daemon-settings.md): the mapped-login gate, and the GitHub board entry.
- [github-identity.md](../github-identity.md): what `github:` turns on.

### Related Documentation

- Investigation: PR #1171, `docs/dev/todo/2026-12-06-rpi-5-not-selectable-investigation.md`.
- Changeset: [2026-12-06-optional-github-config.md](../../../dev/1-WIP/2026-12-06-optional-github-config.md).
