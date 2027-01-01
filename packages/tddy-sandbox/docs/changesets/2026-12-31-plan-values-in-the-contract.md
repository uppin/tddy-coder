# 2026-12-31 — The plan values are in the contract

**Type:** Refactor (#1663, `#flat-t4` n47c)

`SandboxPlan` and its builder, `EgressPolicy` and `SandboxError` moved from `api/` to `contract/src/`. The `:api`
re-exports the modules, so every path is as before.
