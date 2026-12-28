# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The VM image build passes a `TaskRegistryFactory` to `ExecuteOptions::on`, so the
image build's actions spawn through the `Tasks` port.
