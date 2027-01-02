//! The orchestrator's view of the daemon's recorded metrics (`tddy-metrics-store`): which series
//! were recorded, and one series' points over a range. Offered to orchestrator (project-home)
//! sessions only, so an orchestrator diagnosing the next resource incident can read a week of
//! history without shell access to the host.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::project_home_tools::{tool_def, ProjectHomePort};
use crate::ToolOutcome;
use tddy_tool_engine_contract::ToolDef;

pub const LIST_METRIC_SERIES: &str = "ListMetricSeries";
pub const QUERY_METRIC: &str = "QueryMetric";

pub const METRICS_TOOL_NAMES: [&str; 2] = [LIST_METRIC_SERIES, QUERY_METRIC];

/// What a host that records no metrics answers.
pub const NO_METRICS: &str = "this host records no metrics (metrics_store is disabled)";

/// The most points one `QueryMetric` answer carries; past it the answer says it was truncated.
pub const MAX_POINTS: usize = 1_000;

/// How far back a listing looks when no `from` is given.
pub const DEFAULT_LOOKBACK: Duration = Duration::from_secs(24 * 3600);

pub fn is_metrics_tool(name: &str) -> bool {
    METRICS_TOOL_NAMES.contains(&name)
}

/// How a stepped query folds one step's points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricAggregate {
    Avg,
    Min,
    Max,
    Last,
    Rate,
}

/// `ListMetricSeries`, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesListing {
    pub from: SystemTime,
    pub to: SystemTime,
    pub prefix: Option<String>,
}

/// `QueryMetric`, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricQuery {
    pub series: String,
    pub labels: BTreeMap<String, String>,
    pub from: SystemTime,
    pub to: SystemTime,
    pub step: Option<Duration>,
    pub aggregate: MetricAggregate,
    pub max_points: usize,
}

fn time_description() -> &'static str {
    "RFC 3339 (2026-12-04T09:00:00Z) or relative to now: -30m, -2h, -1d"
}

pub fn metrics_tool_defs() -> Vec<ToolDef> {
    vec![
        tool_def(
            LIST_METRIC_SERIES,
            "List the metric series this host recorded in a range (default: the last 24 hours): each with its labels, kind (gauge or counter), unit and first and last sample time. Process memory, descriptors, threads, tasks, disk, every bounded queue and pool (tddy_limit_*), LiveKit reconnects and RPC rates.",
            json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string", "description": time_description() },
                    "to": { "type": "string", "description": time_description() },
                    "prefix": { "type": "string", "description": "Only series whose name starts with this." }
                }
            }),
        ),
        tool_def(
            QUERY_METRIC,
            "One series' points over a range, oldest first, at most 1000 (the answer says when it was truncated — widen step_secs). With step_secs the points are aggregated per step: avg (default), min, max, last, or rate (per-second increase, counters only).",
            json!({
                "type": "object",
                "properties": {
                    "series": { "type": "string", "description": "A name ListMetricSeries returned." },
                    "labels": { "type": "object", "additionalProperties": { "type": "string" }, "description": "The series' labels, exactly." },
                    "from": { "type": "string", "description": time_description() },
                    "to": { "type": "string", "description": time_description() },
                    "step_secs": { "type": "integer", "minimum": 1 },
                    "aggregate": { "type": "string", "enum": ["avg", "min", "max", "last", "rate"] }
                },
                "required": ["series", "from"]
            }),
        ),
    ]
}

/// What the daemon behind the tools does.
#[async_trait]
pub trait MetricsToolPort: ProjectHomePort {
    async fn list_metric_series(
        &self,
        home: &HomeCaller,
        listing: SeriesListing,
    ) -> Result<Value, String> {
        let _ = (home, listing);
        Err(NO_METRICS.to_string())
    }

    async fn query_metric(&self, home: &HomeCaller, query: MetricQuery) -> Result<Value, String> {
        let _ = (home, query);
        Err(NO_METRICS.to_string())
    }
}

/// Run a metrics tool, reading relative times against `now`.
pub async fn execute_metrics_tool(
    port: &dyn MetricsToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
    now: SystemTime,
) -> ToolOutcome {
    match answer(port, home, tool_name, args_json, now).await {
        Ok(value) => ToolOutcome::ok(value.to_string()),
        Err(message) => ToolOutcome::err(format!("{tool_name}: {message}")),
    }
}

async fn answer(
    port: &dyn MetricsToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
    now: SystemTime,
) -> Result<Value, String> {
    if !is_metrics_tool(tool_name) {
        return Err(format!("unknown metrics tool: {tool_name}"));
    }
    let args: Value =
        serde_json::from_str(args_json).map_err(|e| format!("invalid args_json: {e}"))?;
    if !args.is_object() {
        return Err(format!("args_json must be a JSON object, not {args}"));
    }
    match tool_name {
        LIST_METRIC_SERIES => {
            let from = time_argument(&args, "from", now)?.unwrap_or(now - DEFAULT_LOOKBACK);
            let to = time_argument(&args, "to", now)?.unwrap_or(now);
            refuse_from_after_to(from, to)?;
            let prefix = optional_string(&args, "prefix")?;
            port.list_metric_series(home, SeriesListing { from, to, prefix })
                .await
        }
        _ => {
            let series = match args.get("series") {
                Some(Value::String(value)) if !value.trim().is_empty() => value.clone(),
                Some(Value::String(_)) => {
                    return Err("series is required: a name ListMetricSeries returned".to_string())
                }
                Some(other) => {
                    return Err(format!(
                        "series must be a string naming a series, not {other}"
                    ))
                }
                _ => return Err("series is required: a name ListMetricSeries returned".to_string()),
            };
            let labels = labels_argument(&args)?;
            let from = time_argument(&args, "from", now)?.ok_or_else(|| {
                "from is required: RFC 3339 or relative to now (-30m, -2h, -1d)".to_string()
            })?;
            let to = time_argument(&args, "to", now)?.unwrap_or(now);
            refuse_from_after_to(from, to)?;
            let step = step_argument(&args)?;
            let aggregate = aggregate_argument(&args)?;
            port.query_metric(
                home,
                MetricQuery {
                    series,
                    labels,
                    from,
                    to,
                    step,
                    aggregate,
                    max_points: MAX_POINTS,
                },
            )
            .await
        }
    }
}

fn refuse_from_after_to(from: SystemTime, to: SystemTime) -> Result<(), String> {
    if from > to {
        return Err("from must not be after to: `from` is after `to`".to_string());
    }
    Ok(())
}

fn optional_string(args: &Value, field: &str) -> Result<Option<String>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(format!("{field} must be a string, not {other}")),
    }
}

fn time_argument(args: &Value, field: &str, now: SystemTime) -> Result<Option<SystemTime>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => parse_time(field, value, now).map(Some),
        Some(other) => Err(format!(
            "`{field}` must be RFC 3339 or relative to now (-30m, -2h, -1d), not {other}"
        )),
    }
}

fn parse_time(field: &str, raw: &str, now: SystemTime) -> Result<SystemTime, String> {
    let value = raw.trim();
    if let Some(instant) = parse_relative(field, value, now)? {
        return Ok(instant);
    }
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(value) {
        return Ok(system_time_from_chrono(parsed));
    }
    Err(format!(
        "`{field}` must be RFC 3339 or relative to now (-30m, -2h, -1d), not {raw}"
    ))
}

fn parse_relative(field: &str, value: &str, now: SystemTime) -> Result<Option<SystemTime>, String> {
    let Some(rest) = value.strip_prefix('-') else {
        return Ok(None);
    };
    if rest.len() < 2 || !rest.is_ascii() {
        return Ok(None);
    }
    let (digits, unit) = rest.split_at(rest.len() - 1);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let unit_secs: u64 = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 24 * 3600,
        _ => return Ok(None),
    };
    let amount: u64 = digits.parse().map_err(|_| {
        format!("`{field}` must be RFC 3339 or relative to now (-30m, -2h, -1d), not {value}")
    })?;
    let secs = amount.checked_mul(unit_secs).ok_or_else(|| {
        format!("`{field}` must be RFC 3339 or relative to now (-30m, -2h, -1d), not {value}")
    })?;
    now.checked_sub(Duration::from_secs(secs))
        .map(Some)
        .ok_or_else(|| {
            format!("`{field}` must be RFC 3339 or relative to now (-30m, -2h, -1d), not {value}")
        })
}

fn system_time_from_chrono(parsed: chrono::DateTime<chrono::FixedOffset>) -> SystemTime {
    let secs = parsed.timestamp();
    let nanos = parsed.timestamp_subsec_nanos();
    if secs >= 0 {
        SystemTime::UNIX_EPOCH + Duration::new(secs as u64, nanos)
    } else if nanos == 0 {
        SystemTime::UNIX_EPOCH - Duration::from_secs(secs.unsigned_abs())
    } else {
        SystemTime::UNIX_EPOCH - Duration::new(secs.unsigned_abs() - 1, 1_000_000_000 - nanos)
    }
}

fn labels_argument(args: &Value) -> Result<BTreeMap<String, String>, String> {
    match args.get("labels") {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(entries)) => {
            let mut labels = BTreeMap::new();
            for (key, value) in entries {
                match value {
                    Value::String(text) => {
                        labels.insert(key.clone(), text.clone());
                    }
                    other => {
                        return Err(format!(
                            "labels must be an object of strings, not {other} for label {key:?}"
                        ))
                    }
                }
            }
            Ok(labels)
        }
        Some(other) => Err(format!("labels must be an object of strings, not {other}")),
    }
}

fn step_argument(args: &Value) -> Result<Option<Duration>, String> {
    match args.get("step_secs") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => match value.as_u64() {
            Some(secs) if secs >= 1 => Ok(Some(Duration::from_secs(secs))),
            _ => Err(format!(
                "step_secs must be a whole number of seconds >= 1, not {value}"
            )),
        },
    }
}

fn aggregate_argument(args: &Value) -> Result<MetricAggregate, String> {
    match args.get("aggregate") {
        None | Some(Value::Null) => Ok(MetricAggregate::Avg),
        Some(Value::String(value)) => match value.as_str() {
            "avg" => Ok(MetricAggregate::Avg),
            "min" => Ok(MetricAggregate::Min),
            "max" => Ok(MetricAggregate::Max),
            "last" => Ok(MetricAggregate::Last),
            "rate" => Ok(MetricAggregate::Rate),
            other => Err(format!(
                "unknown aggregate {other:?}: aggregate must be one of avg, min, max, last, rate"
            )),
        },
        Some(other) => Err(format!(
            "aggregate must be one of avg, min, max, last, rate, not {other}"
        )),
    }
}
