# Session tokens — the `v2` format

**Module**: the session-token library `packages/tddy-github/session-token/`
(`tddy_github_session_token`), re-exported at the crate root
(`tddy_github::{SessionTokenSigner, SessionTokenVerifier, SessionClaims, KeyId, …}`) and at
`session_token_v2` for existing paths

A session token is the credential a signed-in client presents on every daemon RPC. It is
**stateless**: nothing is stored server-side, and any daemon that knows the signer's public key can
verify it. Each daemon signs with an **Ed25519 key of its own**; no secret is shared between daemons.

This crate owns the *format* only. Key material — generating, persisting and loading the keypair —
and key distribution — learning a peer's public key — belong to `tddy-daemon-auth`
(`DaemonSigningKey`) and its `session-tokens` part (`KeyDirectory`), which depend on this crate and so cannot appear in its
signatures.

## Wire format

```
v2.<base64url(json claims)>.<base64url(ed25519 signature)>
```

- Base64url is **unpadded** (`URL_SAFE_NO_PAD`).
- The signature covers the ASCII bytes of `v2.<base64url(json claims)>` — everything before the last
  `.` — and is 64 bytes (86 characters).
- The claims:

| Field | Type | Meaning |
|---|---|---|
| `kid` | string | The key that signed this token — see [Key id](#key-id) |
| `id` | u64 | GitHub user id (`0` for an identity the daemon resolved locally, e.g. over its Unix socket) |
| `login` | string | GitHub login — what `users.yaml` maps to an OS user |
| `avatar_url`, `name` | string | Display fields |
| `iat`, `exp` | u64 | Issued-at and expiry, Unix seconds |
| `kind` | `"access"` \| `"refresh"` | Which credential this is |
| `session_id` | the session an agent token was minted for, or absent | Set only by `mint_agent`. Absent from a user's token and from an agent token minted before it existed. Optional on the wire like `principal`. A daemon reads an agent's standing role from this session (see [Project concept § Orchestrator sessions](../../../docs/ft/daemon/project-concept.md#orchestrator-sessions)); an agent token without it proves no session and is granted no role |
| `principal` | `"agent"`, or absent | Absent for a user's token. `"agent"` (`TokenPrincipal::Agent`) marks a token minted for a session's agent, which a daemon then tells apart from the user it names. Optional on the wire (`serde(default, skip_serializing_if = "Option::is_none")`): a user's token is byte-for-byte what it was without the field, a token minted before it existed reads as a user's, and a verifier that predates it ignores it. The signature covers it; an unknown value is `Malformed` |

## Key id

`kid` is **derived from the public key**, never assigned:

```
kid = base64url_nopad( SHA-256( SPKI DER of the Ed25519 public key )[0..16] )
```

22 characters. Because it is a digest of the key, two daemons cannot collide on one, a daemon cannot
change its id without changing its key, and a key resolved for a `kid` can never go stale — a
verifier may cache it forever. `KeyId::parse` accepts only that exact shape: 16 bytes in canonical
unpadded base64url, so one key can never be named two ways.

The same SPKI DER (`tddy_github_session_token::spki_der`) is what a daemon publishes as its public key.

## Signing

`SessionTokenSigner::new(signing_key)` takes the daemon's `ed25519_dalek::SigningKey` and derives the
`KeyId` from its public half, so a signer can never stamp an id that is not its own. `mint_access` and
`mint_refresh` mint the two credentials with their fixed lifetimes; `mint_kind_with_issued_at` is the
general seam, with a clock argument so a test can mint an already-expired token without sleeping, and
`mint_agent_with_issued_at` is the same seam for `mint_agent`.

| Credential | Lifetime | Used for |
|---|---|---|
| access (`SESSION_TOKEN_TTL`) | 5 minutes | Every RPC |
| agent access (`AGENT_TOKEN_TTL`) | 24 hours | A session agent's own credential |
| refresh (`REFRESH_TOKEN_TTL`) | 7 days, slid forward on each refresh | `RefreshSession` only |

`mint_agent(user, ttl, session_id)` mints an access token for `user` that carries `principal: "agent"` and the `session_id` the agent runs for. Every
credential handed to an agent goes through it (`tddy-session-split`'s `mint_agent_session_token`: the
local coding agent's tool server, the split agent, the sandboxed-codebase and project-home agents);
the local CLI's `MintLocalToken` and the room poller's token stay user tokens. A daemon reads the
principal off a token its own keys verify, and only then treats the caller as the agent — an agent
token no trusted key signed is unauthenticated.

**An agent's token outlives one minting through renewal, not re-issue.** An agent holds no refresh
token, so the agent process's `tddy-tools --mcp` renews its own token over the daemon route while it
is still valid (`tddy-session-tool-client`'s `session_token` module, every 15 min once less than 6 h
of the 24 h is left). Only the daemon that signed the token renews it —
`tddy_daemon_auth_session_tokens::SessionTokens::renew_agent` accepts a still-valid agent access token signed by
**this** daemon for the session the renewal names, and mints a fresh `AGENT_TOKEN_TTL` token with the
same identity, principal and session. An expired token is never revived: renewal extends a
credential, it does not replace one — a token that expired anyway is re-minted when the daemon
resumes the session.

The `kind` is enforced in both directions by the callers: a refresh token never authenticates an RPC,
and an access token never mints.

## Verifying

Verification is **two steps with a lookup between them**, and the lookup is not this crate's:

1. `SessionTokenVerifier::key_id_of(token)` reads the `kid` **without trusting it** — it only says
   which key to fetch.
2. The caller resolves that `kid` to a public key: its own key, or one a peer published
   (`tddy_daemon_auth_session_tokens::DirectorySessionTokenVerifier` does this through its `KeyDirectory`).
3. `SessionTokenVerifier::verify(token, &key, now)` checks that the claims' `kid` *is* that key's id,
   checks the signature (`verify_strict`), then the expiry.

`SessionTokenAuthority` is the one-method trait (`async fn verify(&self, token)`) that wraps all three
for a caller that does not care how the key was found — `AuthServiceImpl` verifies through it.

A token is minted the same way whichever GitHub sign-in flow completed — the redirect flow's
`ExchangeCode` or the device flow's `PollDeviceLogin` — because both go through one
`AuthServiceImpl::complete_login`. See [device-flow.md](./device-flow.md).

## Rejections

`SessionTokenError`:

| Variant | When |
|---|---|
| `Malformed` | Not `<version>.<payload>.<signature>`; a segment that is not base64url / JSON; claims missing a field, `kind` included; a signature that is not 64 bytes; a `kid` that is not a key id |
| `UnsupportedVersion` | A well-formed token of another version — a `v1` token, most of all. Reported by version rather than as a bad signature, so a rollout is diagnosable |
| `InvalidSignature` | The signature does not verify, or the key supplied is not the key the token names |
| `Expired` | Correctly signed, but `exp` has passed |
| `UnknownKeyId(kid)` | Well-formed, but no key is known for its `kid` — the one rejection a later retry can fix (the signer may not have announced itself yet) |

There is **no fallback** anywhere in this path: an unknown key is refused, not tried against some
other key, and a `v1` token is refused, not migrated.

## `v1`, retired

`v1` was `v1.<payload>.<32-byte HMAC-SHA256 tag>`, keyed on `livekit.api_secret` — one secret every
daemon in a deployment held. It is not implemented: a `v1` token is `UnsupportedVersion`, with no
migration window, so a client still holding one signs in again.
