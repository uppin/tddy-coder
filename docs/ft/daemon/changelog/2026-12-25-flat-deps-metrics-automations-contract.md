# 2026-12-25 — Metrics and automations sit behind their own interfaces

The daemon behaves as before: the same metrics, resource history, freeze captures and automations. Internally, the
modules that count, sample, capture or manage automations now build against a small interface instead of the whole
metrics or automations module. See the
[changeset](../../../dev/changesets/2026-12-25-flat-deps-metrics-automations-contract.md).
