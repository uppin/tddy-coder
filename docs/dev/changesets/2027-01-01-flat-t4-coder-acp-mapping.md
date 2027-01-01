# 2027-01-01 — The ACP mapping is `tddy-coder`'s, and `tddy-acp` is gone

**Type:** Refactor (#1672, `#flat-t4` 54g)

- `tddy-acp`'s `mapping.rs` is `tddy-coder`'s `acp_mapping.rs`, moved whole with its eight tests. `tddy-coder` was the only
  user, the ACP-host bridge included (`tddy_coder::acp_host`).
- The crate `tddy-acp` is deleted: the mapping was all it held.
- Allowlist rows P68 (`tddy-coder` -> `tddy-acp`) and P4 (`tddy-acp` -> `tddy-core`) are cut. `tddy-coder` gains no dependency.
- No behaviour change.
