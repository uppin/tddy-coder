# 2026-12-31 — The persistent tool home is a rule of declared tools

**Type:** Refactor (#1662, `#flat-t4` n47b)

- `homes` (`persistent_home_on`, `legacy_home`, `HomeError`, `HOMES_DIR`) is a module of `tddy-actions-tools`,
beside the `home:` section it answers, with its suite `persistent_home_unit`.
- `tddy-sandbox-recipes` calls it from `lower_home`, and has no `thiserror` dependency.
- `tddy-agent-launch` does not depend on `tddy-sandbox-recipes`. Allowlist row P22 is cut.
- Row P160 (`tddy-daemon-sandbox` to `tddy-sandbox-recipes`) stands, for node 47c.
- Lines (production / tests): `tddy-actions/tools` 952 / 798; `tddy-sandbox-recipes` 567 / 907;
  `tddy-daemon-sandbox` 5,001 / 1,911; `tddy-agent-launch` 36,164 / 18,940 (over the limit).
