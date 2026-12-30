//! The sampler: every source read on a tick, recorded together, a failing source costing only its
//! own series; and the daemon's assembly over the standard sources.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_limits::{LimitKind, LimitRegistry, LimitSpec};
use tddy_metrics::OsProcesses;
use tddy_metrics_store::api::{SeriesKind, TimeRange};
use tddy_metrics_store::{
    daemon_store, MetricsSampler, MetricsStore, Sample, SampleSource, SampledSources,
    SessionProcessMetrics, StoreConfig, TaskCounts, METRICS_DIR,
};

/// 2026-12-04T12:00:00Z.
fn noon() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_342_400 + 12 * 3600)
}

fn around_noon() -> TimeRange {
    TimeRange {
        from: noon() - Duration::from_secs(60),
        to: noon() + Duration::from_secs(60),
    }
}

fn two_running_tasks() -> TaskCounts {
    Arc::new(|| vec![("running".to_string(), 2)])
}

fn series_names(store: &MetricsStore) -> Vec<String> {
    let mut names: Vec<String> = store
        .list_series(around_noon())
        .expect("listed")
        .into_iter()
        .map(|s| s.name)
        .collect();
    names.sort();
    names.dedup();
    names
}

struct AFixedSource;

impl SampleSource for AFixedSource {
    fn name(&self) -> &'static str {
        "fixed"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        Ok(vec![Sample {
            name: "fixed_gauge".to_string(),
            labels: BTreeMap::new(),
            kind: SeriesKind::Gauge,
            unit: "count".to_string(),
            value: 7.0,
        }])
    }
}

struct ABrokenSource;

impl SampleSource for ABrokenSource {
    fn name(&self) -> &'static str {
        "broken"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        Err("cannot read".to_string())
    }
}

fn a_store_in(dir: &Path) -> Arc<MetricsStore> {
    Arc::new(
        MetricsStore::open(
            Arc::new(tddy_fs_testing::DiskFs),
            dir,
            StoreConfig { retention_days: 7 },
            noon(),
        )
        .expect("the store opens"),
    )
}

#[tokio::test]
async fn one_tick_records_process_task_disk_and_limit_series() {
    // Given a daemon store with one registered limit
    let data_dir = tempfile::tempdir().expect("tempdir");
    let limits = LimitRegistry::new();
    let _lane = limits
        .register(LimitSpec::new("work_queue.query_branch_lane", LimitKind::Pool).with_capacity(4));
    let (store, sampler) = daemon_store(
        Arc::new(tddy_fs_testing::DiskFs),
        data_dir.path(),
        StoreConfig { retention_days: 7 },
        SampledSources {
            limits,
            tasks: two_running_tasks(),
            processes: Arc::new(OsProcesses),
            sessions: SessionProcessMetrics::Off,
        },
        noon(),
    )
    .expect("the daemon store opens");

    // When
    sampler.tick(noon()).expect("a tick");

    // Then
    let names = series_names(&store);
    for expected in [
        "process_resident_memory_bytes",
        "process_open_fds",
        "process_threads",
        "tddy_tasks",
        "disk_free_bytes",
        "tddy_limit_depth",
    ] {
        assert!(
            names.contains(&expected.to_string()),
            "missing {expected} in {names:?}"
        );
    }
}

#[tokio::test]
async fn the_daemon_store_writes_todays_metrics_file_on_its_first_tick() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let (_store, sampler) = daemon_store(
        Arc::new(tddy_fs_testing::DiskFs),
        data_dir.path(),
        StoreConfig { retention_days: 7 },
        SampledSources {
            limits: LimitRegistry::new(),
            tasks: two_running_tasks(),
            processes: Arc::new(OsProcesses),
            sessions: SessionProcessMetrics::Off,
        },
        noon(),
    )
    .expect("the daemon store opens");

    // When
    sampler.tick(noon()).expect("a tick");

    // Then
    assert!(
        data_dir
            .path()
            .join(METRICS_DIR)
            .join("2026-12-04.sqlite")
            .is_file(),
        "today's file is under <data dir>/metrics"
    );
}

#[test]
fn a_failing_source_does_not_stop_the_others_from_being_recorded() {
    // Given
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());
    let sampler = MetricsSampler::new(
        Arc::clone(&store),
        vec![Arc::new(ABrokenSource), Arc::new(AFixedSource)],
    );

    // When
    let recorded = sampler.tick(noon()).expect("a tick");

    // Then
    assert_eq!(
        (recorded, series_names(&store)),
        (1, vec!["fixed_gauge".to_string()])
    );
}
