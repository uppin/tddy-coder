# 2027-01-01 — The daemon's auth is handed its token service

**Type:** Refactor (#1688, `#flat-t4` 33b)

- `tddy-daemon-auth` takes the generated protocol from `tddy-service-interface` and no longer depends on
  `tddy-service`. Allowlist row P104 is cut.
- `build_token_service_entry` takes a fourth argument, the function that builds a mint behind the login gate
  it is handed. The daemon passes `TokenServiceImpl::authenticated`.
- `TokenProvider` and `SessionTokenAuthenticator` are defined in `tddy_service_interface::token_minting`.
  `tddy-service` re-exports neither; `tddy-daemon`, `tddy-coder-cli` and `tddy-livekit-compat-tests` depend
  on the interface for them.
- No behaviour changes: same gates, order, messages, TTL and wire coordinates.
