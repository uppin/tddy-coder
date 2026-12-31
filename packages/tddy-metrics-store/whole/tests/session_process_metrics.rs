//! Every live session's process tree, recorded on each tick: footprint, resident memory, CPU time
//! (reaped children included) and process count per session, its five largest processes with their
//! parents, failures that cost only the failing session, and the `session_processes` switch.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use support::{
    a_held_child, a_reaped_pid, release, ProcessFamily, FOUR_PROCESS_TREE, REAPED_CPU_CHILD,
};
use tddy_limits::LimitRegistry;
use tddy_metrics::OsProcesses;
use tddy_metrics_store::api::{Aggregate, SeriesQuery, SessionProcessRoots, TimeRange};
use tddy_metrics_store::{
    daemon_store, MetricsSampler, MetricsStore, SampledSources, SessionProcessMetrics,
    SessionProcessSource, SessionRootsProvider, StoreConfig, TaskCounts,
};

const SESSION_SERIES: [&str; 6] = [
    "session_cpu_seconds_total",
    "session_memory_footprint_bytes",
    "session_process_count",
    "session_process_footprint_bytes",
    "session_process_rss_bytes",
    "session_rss_bytes",
];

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

fn no_tasks() -> TaskCounts {
    Arc::new(Vec::new)
}

fn sessions(roots: &[(&str, &[u32])]) -> SessionRootsProvider {
    let roots: Vec<SessionProcessRoots> = roots
        .iter()
        .map(|(session_id, pids)| SessionProcessRoots {
            session_id: (*session_id).to_string(),
            pids: pids.to_vec(),
        })
        .collect();
    Arc::new(move || roots.clone())
}

fn one_tick_of(store: &Arc<MetricsStore>, roots: SessionRootsProvider) {
    MetricsSampler::new(
        Arc::clone(store),
        vec![Arc::new(SessionProcessSource::new(
            Arc::new(OsProcesses),
            roots,
        ))],
    )
    .tick(noon())
    .expect("a tick");
}

/// One recorded value of one series.
#[derive(Debug, Clone, PartialEq)]
struct Recorded {
    name: String,
    labels: BTreeMap<String, String>,
    value: f64,
}

impl Recorded {
    fn label(&self, key: &str) -> &str {
        self.labels
            .get(key)
            .unwrap_or_else(|| panic!("{} has no {key} label: {self:?}", self.name))
    }
}

fn recorded(store: &MetricsStore) -> Vec<Recorded> {
    store
        .list_series(around_noon())
        .expect("listed")
        .into_iter()
        .map(|series| {
            let answer = store
                .query(&SeriesQuery {
                    name: series.name.clone(),
                    labels: series.labels.clone(),
                    range: around_noon(),
                    step: None,
                    aggregate: Aggregate::Last,
                    max_points: 10,
                })
                .expect("queried");
            Recorded {
                name: series.name,
                labels: series.labels,
                value: answer.points.last().expect("one point").value,
            }
        })
        .collect()
}

fn of_session<'a>(all: &'a [Recorded], name: &str, session: &str) -> Vec<&'a Recorded> {
    all.iter()
        .filter(|r| r.name == name && r.labels.get("session").map(String::as_str) == Some(session))
        .collect()
}

fn the_one<'a>(all: &'a [Recorded], name: &str, session: &str) -> &'a Recorded {
    let found = of_session(all, name, session);
    assert_eq!(
        found.len(),
        1,
        "exactly one {name} for {session}: {found:?}"
    );
    found[0]
}

fn sessions_recorded(all: &[Recorded]) -> BTreeSet<String> {
    all.iter()
        .filter(|r| r.name.starts_with("session_"))
        .map(|r| r.label("session").to_string())
        .collect()
}

#[test]
fn a_sessions_agent_children_and_grandchildren_are_counted_with_their_parents() {
    // Given
    let mut family = ProcessFamily::spawn(FOUR_PROCESS_TREE);
    let (root, subshell, grandchild, child) = (
        family.root_pid(),
        family.reported("subshell"),
        family.reported("grandchild"),
        family.reported("child"),
    );
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(&store, sessions(&[("s1", &[root])]));

    // Then
    let all = recorded(&store);
    let count = the_one(&all, "session_process_count", "s1");
    let links: BTreeSet<(String, String)> =
        of_session(&all, "session_process_footprint_bytes", "s1")
            .into_iter()
            .map(|r| (r.label("pid").to_string(), r.label("ppid").to_string()))
            .collect();
    assert_eq!(
        (count.value, count.label("source"), links),
        (
            4.0,
            "walk",
            BTreeSet::from([
                (root.to_string(), std::process::id().to_string()),
                (subshell.to_string(), root.to_string()),
                (grandchild.to_string(), subshell.to_string()),
                (child.to_string(), root.to_string()),
            ])
        )
    );
}

#[test]
fn each_recorded_process_is_labelled_with_its_pid_parent_and_command() {
    // Given
    let held = a_held_child();
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(&store, sessions(&[("s1", &[held.id()])]));

    // Then
    let all = recorded(&store);
    let labels = the_one(&all, "session_process_rss_bytes", "s1")
        .labels
        .clone();
    let expected = BTreeMap::from([
        ("session".to_string(), "s1".to_string()),
        ("source".to_string(), "walk".to_string()),
        ("pid".to_string(), held.id().to_string()),
        ("ppid".to_string(), std::process::id().to_string()),
        ("command".to_string(), "cat".to_string()),
    ]);
    release(held);
    assert_eq!(labels, expected);
}

#[test]
fn a_sessions_totals_are_the_sums_of_its_processes() {
    // Given a tree of four — fewer than five, so every process is recorded individually
    let mut family = ProcessFamily::spawn(FOUR_PROCESS_TREE);
    family.reported("subshell");
    family.reported("grandchild");
    family.reported("child");
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(&store, sessions(&[("s1", &[family.root_pid()])]));

    // Then — one walk feeds both, so the totals equal the per-process sums exactly
    let all = recorded(&store);
    let sum = |name: &str| -> f64 { of_session(&all, name, "s1").iter().map(|r| r.value).sum() };
    assert_eq!(
        (
            the_one(&all, "session_memory_footprint_bytes", "s1").value,
            the_one(&all, "session_rss_bytes", "s1").value,
        ),
        (
            sum("session_process_footprint_bytes"),
            sum("session_process_rss_bytes"),
        )
    );
}

#[test]
fn cpu_time_of_a_child_that_exited_stays_in_the_session_total() {
    // Given a session whose sh ran a CPU-bound awk to completion and reaped it
    let mut family = ProcessFamily::spawn(REAPED_CPU_CHILD);
    family.reported("done");
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(&store, sessions(&[("s1", &[family.root_pid()])]));

    // Then — CPU time is measured, not chosen: the awk loop costs ~0.4 s on an M-series Mac
    let cpu = the_one(&recorded(&store), "session_cpu_seconds_total", "s1").value;
    assert!(cpu >= 0.1, "the reaped awk's time is in the total: {cpu}");
}

#[test]
fn only_the_five_largest_processes_are_recorded_individually() {
    // Given a sh with six children — seven processes
    let mut family = ProcessFamily::spawn(
        r#"
for i in 1 2 3 4 5 6; do cat <&3 >/dev/null & done
report started 1
wait
"#,
    );
    family.reported("started");
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(&store, sessions(&[("s1", &[family.root_pid()])]));

    // Then
    let all = recorded(&store);
    let pids_of = |name: &str| -> BTreeSet<String> {
        of_session(&all, name, "s1")
            .into_iter()
            .map(|r| r.label("pid").to_string())
            .collect()
    };
    let (footprint_pids, rss_pids) = (
        pids_of("session_process_footprint_bytes"),
        pids_of("session_process_rss_bytes"),
    );
    assert_eq!(
        (
            the_one(&all, "session_process_count", "s1").value,
            footprint_pids.len(),
            footprint_pids == rss_pids,
        ),
        (7.0, 5, true)
    );
}

#[test]
fn a_session_whose_root_has_exited_records_nothing_while_others_are_recorded() {
    // Given
    let gone = a_reaped_pid();
    let held = a_held_child();
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(
        &store,
        sessions(&[("s-gone", &[gone]), ("s-live", &[held.id()])]),
    );
    release(held);

    // Then
    assert_eq!(
        sessions_recorded(&recorded(&store)),
        BTreeSet::from(["s-live".to_string()])
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_session_with_a_process_the_daemon_may_not_inspect_records_nothing() {
    // Given launchd (pid 1, root's) as one session's root — these tests run unprivileged
    let held = a_held_child();
    let dir = tempfile::tempdir().expect("tempdir");
    let store = a_store_in(dir.path());

    // When
    one_tick_of(
        &store,
        sessions(&[("s-launchd", &[1]), ("s-live", &[held.id()])]),
    );
    release(held);

    // Then
    assert_eq!(
        sessions_recorded(&recorded(&store)),
        BTreeSet::from(["s-live".to_string()])
    );
}

#[test]
fn with_session_processes_off_no_session_series_is_recorded() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let (store, sampler) = daemon_store(
        Arc::new(tddy_fs_testing::DiskFs),
        data_dir.path(),
        StoreConfig { retention_days: 7 },
        SampledSources {
            limits: LimitRegistry::new(),
            tasks: no_tasks(),
            processes: Arc::new(OsProcesses),
            sessions: SessionProcessMetrics::Off,
        },
        noon(),
    )
    .expect("the daemon store opens");

    // When
    sampler.tick(noon()).expect("a tick");

    // Then
    let all = recorded(&store);
    let names: BTreeSet<&str> = all.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        (
            names.contains("process_resident_memory_bytes"),
            names
                .iter()
                .filter(|name| name.starts_with("session_"))
                .count(),
        ),
        (true, 0)
    );
}

#[test]
fn with_session_processes_on_the_daemon_store_records_the_sessions_its_provider_reports() {
    // Given
    let held = a_held_child();
    let pid = held.id();
    let asked = Arc::new(AtomicUsize::new(0));
    let provider: SessionRootsProvider = {
        let asked = Arc::clone(&asked);
        Arc::new(move || {
            asked.fetch_add(1, Ordering::SeqCst);
            vec![SessionProcessRoots {
                session_id: "s1".to_string(),
                pids: vec![pid],
            }]
        })
    };
    let data_dir = tempfile::tempdir().expect("tempdir");
    let (store, sampler) = daemon_store(
        Arc::new(tddy_fs_testing::DiskFs),
        data_dir.path(),
        StoreConfig { retention_days: 7 },
        SampledSources {
            limits: LimitRegistry::new(),
            tasks: no_tasks(),
            processes: Arc::new(OsProcesses),
            sessions: SessionProcessMetrics::On(provider),
        },
        noon(),
    )
    .expect("the daemon store opens");

    // When
    sampler.tick(noon()).expect("a tick");
    release(held);

    // Then
    let all = recorded(&store);
    let names: BTreeSet<&str> = all
        .iter()
        .filter(|r| r.labels.get("session").map(String::as_str) == Some("s1"))
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(
        (asked.load(Ordering::SeqCst), names),
        (1, BTreeSet::from(SESSION_SERIES))
    );
}
