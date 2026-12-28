# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The hermetic build action acceptance passes a `TaskRegistryFactory` to
`ExecuteOptions::on`, matching the executor's new factory parameter.
