# 2027-01-01 — The crate holds its ACP mapping

**Type:** Refactor (#1672, `#flat-t4` 54g)

- `acp_mapping` maps tddy's workflow types to and from ACP, for the `--acp` agent (`acp_agent`) and the ACP-host bridge
  (`acp_host`). It was `tddy_acp::mapping`, and that crate is deleted.
- Allowlist row P68 is cut. No behaviour change.
