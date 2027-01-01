# 2026-12-31 — The persistent tool home is a rule of declared tools

**Type:** Refactor (#1662, `#flat-t4` n47b)

`lower_home` calls `tddy_actions_tools::homes::persistent_home_on`. The crate has no `homes` module
and no `thiserror` dependency.
