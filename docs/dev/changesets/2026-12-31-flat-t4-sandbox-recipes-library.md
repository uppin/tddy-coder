# 2026-12-31 — The sandbox recipes are a library

**Type:** Refactor (#1663, `#flat-t4` n47c)

- The plan values (`builder.rs`, `network.rs`, `error.rs`) are in `tddy-sandbox-contract`; `tddy-sandbox:api` re-exports
  them, so no caller changes.
- The recipes take a route as their own `JailRoute`; `tddy-daemon-sandbox` converts the harness route where it builds a
  runner's plan.
- `HostBinaryLibraries` (`otool -L`) is in `tddy-daemon-sandbox`, its only user.
- `tddy-sandbox-recipes` is a library (guide, _Corrections_); allowlist row P160 leaves. No signature of
  `tddy-daemon-sandbox` changes.
- Lines (production / tests): `tddy-sandbox/contract` 664 / 0; `tddy-sandbox:api` 27 / 0; `tddy-sandbox-recipes`
  532 / 916; `tddy-daemon-sandbox` 5,087 / 1,911.
