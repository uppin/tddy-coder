# Session-token renewal (tddy-session-tool-client)

A session agent's own token lives `tddy_github::AGENT_TOKEN_TTL` — 24 h — and the agent holds no
refresh token. Two renewals keep it alive: `tddy-tools --mcp` renews it in its own memory while it
runs, and the daemon renews a local CLI session's token **on disk** for the short-lived
`tddy-tools` runs the agent starts from its shell, so a session that outlives one minting keeps its
tools ([`src/session_token.rs`](../src/session_token.rs)). Without them an agent whose token
expired lost every tool call at once, and an orchestrator — no shell — had no way out.

## How a renewal runs

`spawn_session_token_renewal`, started by `tddy-tools --mcp` beside its tool server, checks every
`RENEWAL_CHECK_INTERVAL` (15 min). A check asks `renew_session_token_if_due`:

- **Not due** — the token has more than `RENEWAL_MARGIN` (6 h, a quarter of the TTL, room for a
  laptop that sleeps through several checks) left.
- **Due** — the reserved exec-tool call `tddy.token.RenewAgentSession` goes to the agent's **own**
  daemon, the one that signed the token, over the agent-tool UDS or the daemon HTTP route. The
  request names no `daemon_instance_id`, so nothing forwards it: a codebase host cannot renew a
  token another host issued. The daemon answers a fresh `AGENT_TOKEN_TTL` token and its expiry; the
  renewed token is held in this process and **every later tool call carries it**
  (`current_session_token`, in place of the bare `TDDY_REMOTE_SESSION_TOKEN` read). A failed
  renewal is logged and retried at the next check.
- **Not renewable** — this process reaches no daemon that renews: a sandbox socket (authenticated
  by the connection itself) or a room transport. The renewal loop ends.

The first check runs at start with the expiry unknown, so a spawned agent renews once immediately.

The daemon's side of the call is `tddy-daemon-rpc`'s `exec_tool/agent_token_renewal.rs`, and the
re-mint itself is `tddy_daemon_auth_session_tokens::SessionTokens::renew_agent` — see
[tddy-github session tokens](../../tddy-github/docs/session-token.md) for the token format and the
lifetime, and [tddy-daemon-auth auth-service.md](../../tddy-daemon-auth/docs/auth-service.md) for
the renewal's refusals.

## The token file a local CLI session carries

A short-lived `tddy-tools` run (`send`, `monitor`, `call-tool`, `list-tools`) starts in a fresh
process: it inherits the spawn-time `TDDY_REMOTE_SESSION_TOKEN` and none of `--mcp`'s in-memory
renewal. For a locally launched CLI session — an ordinary session, a project-home or orchestrator
main — the daemon therefore writes the agent's token to `<session_dir>/agent-session-token`
(owner-only `0600`, replaced atomically) at every start and resume, and exports its path as
`TDDY_REMOTE_SESSION_TOKEN_FILE` (`SESSION_TOKEN_FILE_ENV`) beside the session transport. The
daemon renews that file; [tddy-agent-launch token renewal](../../tddy-agent-launch/docs/agent-token-renewal.md)
describes its side.

`current_session_token()` (over the testable `resolve_current_session_token(lookup, in_memory)`)
resolves the token a call carries:

- **The file and the in-memory renewal** — of the token in the file `TDDY_REMOTE_SESSION_TOKEN_FILE`
  names (when set, readable and non-blank) and the one `tddy-tools --mcp` renewed in memory, the
  one that **expires last** (`SessionTokenVerifier::unverified_expiry`, a choice between two tokens
  the caller already holds, never a trust decision — the daemon verifies whichever is sent). On a
  tie, or when neither expiry can be read, the file wins: the daemon maintains it.
- **`TDDY_REMOTE_SESSION_TOKEN`** — only when neither exists. The file therefore outranks the
  spawn-time variable (it only ever holds a token at least as fresh), which is the one departure
  from "an explicit `TDDY_REMOTE_*` variable wins".
- A file named by the variable but missing, unreadable or blank is "no file token", logged at
  `warn` when unreadable; the call falls back as above.

A session with no token file (a split session, a legacy caller) behaves exactly as before:
in-memory renewal, then `TDDY_REMOTE_SESSION_TOKEN`. The session pointer does not carry the file, so
a `tddy-tools` that finds its session only through the pointer reads no file token.

## Tests

```bash
./test -p tddy-session-tool-client --test session_token_renewal_acceptance
```

`tests/session_token_renewal_acceptance.rs` — a real Unix-socket daemon stub that accepts one token
and retires it on renewal: a token near expiry is renewed under the spawn token, addressed to the
agent's own daemon with no `daemon_instance_id`, and a later call carrying the renewed token
succeeds after the old one stopped working; a token with plenty of life left draws nothing from the
daemon.

`tests/session_token_file.rs` — a real Unix-socket daemon stub and real signed tokens: a call whose
spawn-time token has expired succeeds once the token file holds a renewed one; with real expiries,
an in-memory token that expires later beats the file, an expired file loses to a valid in-memory
token, and an unreadable file falls back to the environment; on a tie the file wins.
