# 2026-12-05 — Bounded resources register a named, visible limit

Bounded resources in the daemon register a named limit with the new `tddy-limits` registry and
report capacity, depth, high-water mark, rejections and drops. On `/metrics`, every live limit
appears as the five `tddy_limit_*` families labelled by limit name and kind. The QueryBranch
blocking lane is the first registered limit (`work_queue.query_branch_lane`), so its saturation —
permits in use and refusals — is visible to an operator scraping the endpoint. See
[Prometheus metrics](../daemon-settings.md#prometheus-metrics).
