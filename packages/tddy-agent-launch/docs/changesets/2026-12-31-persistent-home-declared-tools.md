# 2026-12-31 — The persistent tool home is a rule of declared tools

**Type:** Refactor (#1662, `#flat-t4` n47b)

The crate does not depend on `tddy-sandbox-recipes`: `jail_launch` resolves a persistent home through
`tddy_actions_tools::homes`.
