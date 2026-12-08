//! The two metrics tools answered on this host (`#bounds` 12/13), over the daemon's
//! `MetricsStore`. The role gate is upstream ([`super::caller::project_home_caller`]): every caller
//! here is an orchestrator.

use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_metrics_store::{Aggregate, SeriesQuery, StoreError, TimeRange};
use tddy_tool_engine::metrics_tools::{
    MetricAggregate, MetricQuery, MetricsToolPort, SeriesListing, NO_METRICS,
};
use tddy_worktree_service::session_target::HomeCaller;

use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

#[async_trait]
impl MetricsToolPort for DaemonProjectHome {
    async fn list_metric_series(
        &self,
        _home: &HomeCaller,
        listing: SeriesListing,
    ) -> Result<Value, String> {
        let store = self
            .metrics_store
            .clone()
            .ok_or_else(|| NO_METRICS.to_string())?;
        let range = TimeRange {
            from: listing.from,
            to: listing.to,
        };
        let prefix = listing.prefix.clone();
        let series = tokio::task::spawn_blocking(move || store.list_series(range))
            .await
            .map_err(|error| format!("listing metric series failed: {error}"))?
            .map_err(|error: StoreError| error.to_string())?;
        let mut series: Vec<_> = series
            .into_iter()
            .filter(|info| match prefix.as_deref() {
                None => true,
                Some(p) => info.name.starts_with(p),
            })
            .collect();
        series.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.labels.cmp(&b.labels)));
        let series: Vec<Value> = series
            .into_iter()
            .map(|info| {
                json!({
                    "name": info.name,
                    "labels": info.labels,
                    "kind": match info.kind {
                        tddy_metrics_store::SeriesKind::Gauge => "gauge",
                        tddy_metrics_store::SeriesKind::Counter => "counter",
                    },
                    "unit": info.unit,
                    "first": format_rfc3339(info.first),
                    "last": format_rfc3339(info.last),
                })
            })
            .collect();
        Ok(json!({ "series": series }))
    }

    async fn query_metric(&self, _home: &HomeCaller, query: MetricQuery) -> Result<Value, String> {
        let store = self
            .metrics_store
            .clone()
            .ok_or_else(|| NO_METRICS.to_string())?;
        let series_name = query.series.clone();
        let labels = query.labels.clone();
        let labels_json = serde_json::to_string(&labels).unwrap_or_else(|_| "{}".to_string());
        let aggregate = query.aggregate;
        let step = query.step;
        let store_query = SeriesQuery {
            name: query.series.clone(),
            labels: query.labels.clone(),
            range: TimeRange {
                from: query.from,
                to: query.to,
            },
            step: query.step,
            aggregate: to_store_aggregate(query.aggregate),
            max_points: query.max_points,
        };
        let range = store_query.range;
        let answer = tokio::task::spawn_blocking(move || {
            // Existence is judged in the asked range: `query` answers empty points for a
            // series it does not hold there, which is also a recorded series' answer only
            // when it has no samples there — both are "not recorded in that range".
            let recorded = store
                .list_series(range)?
                .into_iter()
                .any(|info| info.name == store_query.name && info.labels == store_query.labels);
            if !recorded {
                return Ok(None);
            }
            store.query(&store_query).map(Some)
        })
        .await
        .map_err(|error| format!("querying metric series failed: {error}"))?
        .map_err(|error: StoreError| error.to_string())?;
        let Some(answer) = answer else {
            return Err(format!(
                "no series named {series_name} with labels {labels_json} was recorded in that range"
            ));
        };
        let points: Vec<Value> = answer
            .points
            .into_iter()
            .map(|point| json!({ "at": format_rfc3339(point.at), "value": point.value }))
            .collect();
        Ok(json!({
            "series": series_name,
            "labels": labels,
            "aggregate": aggregate_name(aggregate),
            "step_secs": step.map(|step: Duration| step.as_secs()),
            "points": points,
            "truncated": answer.truncated,
        }))
    }
}

fn to_store_aggregate(aggregate: MetricAggregate) -> Aggregate {
    match aggregate {
        MetricAggregate::Avg => Aggregate::Avg,
        MetricAggregate::Min => Aggregate::Min,
        MetricAggregate::Max => Aggregate::Max,
        MetricAggregate::Last => Aggregate::Last,
        MetricAggregate::Rate => Aggregate::Rate,
    }
}

fn aggregate_name(aggregate: MetricAggregate) -> &'static str {
    match aggregate {
        MetricAggregate::Avg => "avg",
        MetricAggregate::Min => "min",
        MetricAggregate::Max => "max",
        MetricAggregate::Last => "last",
        MetricAggregate::Rate => "rate",
    }
}

/// Format `at` as RFC 3339 in UTC, e.g. `2026-12-04T09:00:00Z` (with `.mmm` when needed).
fn format_rfc3339(at: SystemTime) -> String {
    let duration = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let secs = duration.as_secs() as i64;
    let millis = duration.subsec_millis();
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let (hour, minute, second) = (day_secs / 3600, (day_secs % 3600) / 60, day_secs % 60);
    if millis == 0 {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
    }
}

/// Howard Hinnant's `civil_from_days`, as in `tddy-metrics-store`'s day formatting.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}
