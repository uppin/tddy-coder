//! The day-file store: one SQLite file per UTC day, retention by deleting whole files, listings and
//! range queries across files. Timestamps are given, never read from the clock.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_metrics_store::api::{Aggregate, Point, SeriesKind, SeriesQuery, StoreError, TimeRange};
use tddy_metrics_store::{MetricsStore, Sample, StoreConfig};

/// 2026-12-04T00:00:00Z.
const DEC_4: u64 = 1_796_342_400;
const DAY: u64 = 86_400;

/// `day` days after 2026-12-04 (negative before), at `hh:mm` UTC.
fn at(day: i64, hh: u64, mm: u64) -> SystemTime {
    let secs = (DEC_4 as i64 + day * DAY as i64) as u64 + hh * 3600 + mm * 60;
    UNIX_EPOCH + Duration::from_secs(secs)
}

fn a_week() -> StoreConfig {
    StoreConfig { retention_days: 7 }
}

fn a_store_in(dir: &Path, now: SystemTime) -> MetricsStore {
    MetricsStore::open(Arc::new(tddy_fs_testing::DiskFs), dir, a_week(), now)
        .expect("the store opens")
}

fn rss(bytes: f64) -> Sample {
    Sample {
        name: "process_resident_memory_bytes".to_string(),
        labels: BTreeMap::new(),
        kind: SeriesKind::Gauge,
        unit: "bytes".to_string(),
        value: bytes,
    }
}

fn rpc_calls(listener: &str, total: f64) -> Sample {
    Sample {
        name: "tddy_rpc_requests_total".to_string(),
        labels: BTreeMap::from([("listener".to_string(), listener.to_string())]),
        kind: SeriesKind::Counter,
        unit: "count".to_string(),
        value: total,
    }
}

fn day_files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.ends_with(".sqlite"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn a_query(name: &str, from: SystemTime, to: SystemTime) -> SeriesQuery {
    SeriesQuery {
        name: name.to_string(),
        labels: BTreeMap::new(),
        range: TimeRange { from, to },
        step: None,
        aggregate: Aggregate::Avg,
        max_points: 1_000,
    }
}

/// A listed series as (name, labels, kind, first sample, last sample).
type SeriesSummary = (
    String,
    Vec<(String, String)>,
    SeriesKind,
    SystemTime,
    SystemTime,
);

fn values(points: &[Point]) -> Vec<f64> {
    points.iter().map(|p| p.value).collect()
}

#[test]
fn samples_recorded_on_two_utc_days_land_in_two_day_files() {
    // Given
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 23, 0));

    // When
    store
        .record(at(0, 23, 59), &[rss(100.0)])
        .expect("recorded");
    store.record(at(1, 0, 1), &[rss(200.0)]).expect("recorded");

    // Then
    assert_eq!(
        day_files_in(dir.path()),
        vec![
            "2026-12-04.sqlite".to_string(),
            "2026-12-05.sqlite".to_string()
        ]
    );
}

#[test]
fn a_range_query_across_midnight_returns_both_days_in_time_order() {
    // Given
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 23, 0));
    store
        .record(at(0, 23, 58), &[rss(100.0)])
        .expect("recorded");
    store
        .record(at(0, 23, 59), &[rss(110.0)])
        .expect("recorded");
    store.record(at(1, 0, 0), &[rss(120.0)]).expect("recorded");
    store.record(at(1, 0, 1), &[rss(130.0)]).expect("recorded");

    // When
    let answer = store
        .query(&a_query(
            "process_resident_memory_bytes",
            at(0, 23, 0),
            at(1, 1, 0),
        ))
        .expect("answered");

    // Then
    assert_eq!(values(&answer.points), vec![100.0, 110.0, 120.0, 130.0]);
}

#[test]
fn opening_the_store_deletes_day_files_older_than_the_retention_and_keeps_the_rest() {
    // Given ten days of files, written by a store that kept everything
    let dir = tempfile::tempdir().expect("tempdir");
    {
        let keeping_all = MetricsStore::open(
            Arc::new(tddy_fs_testing::DiskFs),
            dir.path(),
            StoreConfig { retention_days: 30 },
            at(-9, 0, 0),
        )
        .expect("the store opens");
        for day in -9..=0 {
            keeping_all
                .record(at(day, 12, 0), &[rss(1.0)])
                .expect("recorded");
        }
    }

    // When a week-long store opens on 2026-12-04
    let _store = a_store_in(dir.path(), at(0, 12, 0));

    // Then — the last seven UTC days, today included
    assert_eq!(
        day_files_in(dir.path()),
        [
            "2026-11-28",
            "2026-11-29",
            "2026-11-30",
            "2026-12-01",
            "2026-12-02",
            "2026-12-03",
            "2026-12-04",
        ]
        .map(|day| format!("{day}.sqlite"))
        .to_vec()
    );
}

#[test]
fn a_day_change_while_recording_purges_the_expired_file() {
    // Given a week-long store holding the oldest day it keeps
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(-6, 12, 0));
    store.record(at(-6, 12, 0), &[rss(1.0)]).expect("recorded");
    store.record(at(0, 23, 59), &[rss(1.0)]).expect("recorded");

    // When the first sample of the next day is recorded
    store.record(at(1, 0, 0), &[rss(1.0)]).expect("recorded");

    // Then — 2026-11-28 left the window, the two newest days stay
    assert_eq!(
        day_files_in(dir.path()),
        vec![
            "2026-12-04.sqlite".to_string(),
            "2026-12-05.sqlite".to_string()
        ]
    );
}

#[test]
fn listing_names_every_series_in_the_range_with_its_labels_kind_and_first_and_last_sample() {
    // Given
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    store
        .record(at(0, 9, 0), &[rss(100.0), rpc_calls("web", 10.0)])
        .expect("recorded");
    store
        .record(at(0, 9, 1), &[rss(110.0), rpc_calls("web", 15.0)])
        .expect("recorded");

    // When
    let series = store
        .list_series(TimeRange {
            from: at(0, 8, 0),
            to: at(0, 10, 0),
        })
        .expect("listed");

    // Then
    let summary: Vec<SeriesSummary> = series
        .into_iter()
        .map(|s| {
            (
                s.name,
                s.labels.into_iter().collect(),
                s.kind,
                s.first,
                s.last,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "process_resident_memory_bytes".to_string(),
                vec![],
                SeriesKind::Gauge,
                at(0, 9, 0),
                at(0, 9, 1)
            ),
            (
                "tddy_rpc_requests_total".to_string(),
                vec![("listener".to_string(), "web".to_string())],
                SeriesKind::Counter,
                at(0, 9, 0),
                at(0, 9, 1)
            ),
        ]
    );
}

#[test]
fn a_stepped_query_aggregates_each_step_by_max() {
    // Given one sample a minute for ten minutes: 0, 10, 20, … 90
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    for minute in 0..10 {
        store
            .record(at(0, 9, minute), &[rss(minute as f64 * 10.0)])
            .expect("recorded");
    }

    // When asked in five-minute steps
    let answer = store
        .query(&SeriesQuery {
            step: Some(Duration::from_secs(300)),
            aggregate: Aggregate::Max,
            ..a_query("process_resident_memory_bytes", at(0, 9, 0), at(0, 9, 10))
        })
        .expect("answered");

    // Then
    assert_eq!(
        answer.points,
        vec![
            Point {
                at: at(0, 9, 0),
                value: 40.0
            },
            Point {
                at: at(0, 9, 5),
                value: 90.0
            }
        ]
    );
}

#[test]
fn rate_over_a_counter_returns_the_per_second_increase() {
    // Given a counter rising by 600 a minute
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    for minute in 0..=4 {
        store
            .record(at(0, 9, minute), &[rpc_calls("web", minute as f64 * 600.0)])
            .expect("recorded");
    }

    // When
    let answer = store
        .query(&SeriesQuery {
            labels: BTreeMap::from([("listener".to_string(), "web".to_string())]),
            step: Some(Duration::from_secs(120)),
            aggregate: Aggregate::Rate,
            ..a_query("tddy_rpc_requests_total", at(0, 9, 0), at(0, 9, 4))
        })
        .expect("answered");

    // Then
    assert_eq!(values(&answer.points), vec![10.0, 10.0]);
}

#[test]
fn rate_over_a_gauge_is_refused_naming_the_kind() {
    // Given
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    store.record(at(0, 9, 0), &[rss(1.0)]).expect("recorded");

    // When
    let refused = store.query(&SeriesQuery {
        step: Some(Duration::from_secs(60)),
        aggregate: Aggregate::Rate,
        ..a_query("process_resident_memory_bytes", at(0, 8, 0), at(0, 10, 0))
    });

    // Then
    assert!(
        matches!(refused, Err(StoreError::NotACounter { ref name }) if name == "process_resident_memory_bytes"),
        "{refused:?}"
    );
}

#[test]
fn labels_select_one_series_among_several_of_the_same_name() {
    // Given two listeners' counters
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    store
        .record(
            at(0, 9, 0),
            &[rpc_calls("web", 5.0), rpc_calls("desktop", 70.0)],
        )
        .expect("recorded");

    // When
    let answer = store
        .query(&SeriesQuery {
            labels: BTreeMap::from([("listener".to_string(), "desktop".to_string())]),
            ..a_query("tddy_rpc_requests_total", at(0, 8, 0), at(0, 10, 0))
        })
        .expect("answered");

    // Then
    assert_eq!(values(&answer.points), vec![70.0]);
}

#[test]
fn an_answer_past_its_point_limit_is_truncated_and_says_so() {
    // Given thirty samples
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path(), at(0, 9, 0));
    for minute in 0..30 {
        store
            .record(at(0, 9, minute), &[rss(minute as f64)])
            .expect("recorded");
    }

    // When at most ten points are wanted
    let answer = store
        .query(&SeriesQuery {
            max_points: 10,
            ..a_query("process_resident_memory_bytes", at(0, 9, 0), at(0, 10, 0))
        })
        .expect("answered");

    // Then
    assert_eq!((answer.points.len(), answer.truncated), (10, true));
}
