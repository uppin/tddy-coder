# 2027-01-01 — The session host and the RPC families name the protocol crate

**Type:** Refactor (#1677, `#flat-t4` 79a)

- `tddy-session-lifecycle` and `tddy-daemon-rpc` name the generated protocol where it is defined,
  `tddy-service-interface`, and no longer depend on `tddy-service`.
- Four tests-only `whole/` parts gain `tddy-service-interface`, because they include support files of
  these two crates.
- Allowlist rows P143 and P302 are cut. No code moves and no behaviour changes.
