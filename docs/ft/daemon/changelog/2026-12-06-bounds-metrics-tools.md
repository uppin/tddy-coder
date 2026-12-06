# 2026-12-06 — Orchestrators read the host's recorded metrics

Two read-only exec tools for orchestrator (project-home) sessions answer from the daemon's
resource-history store (`metrics_store:`): `ListMetricSeries` lists the series recorded in a range
(each with its labels, kind, unit and first and last sample time; default range the last 24 hours,
`prefix` narrows by name) and `QueryMetric` answers one series' points over a range — oldest first,
at most 1,000 (the answer says `truncated`), folded per `step_secs` by `aggregate`: `avg` (default),
`min`, `max`, `last`, or `rate` (per-second increase, counters only). Times are RFC 3339 or
relative (`-30m`, `-2h`, `-1d`); a series the store does not hold in the range is refused naming it,
and a host that records no metrics refuses both tools. The tools are offered to orchestrators only;
an ordinary session is refused at the role gate. Both are documented in
[Resource history § Reading the history](../daemon-settings.md#reading-the-history--the-orchestrators-metrics-tools)
and in [Project concept § Project-home tools](../project-concept.md#project-home-tools); the
project-home prompt names them beside the automation tools.
See [Resource history](../daemon-settings.md#resource-history-metrics_store).
