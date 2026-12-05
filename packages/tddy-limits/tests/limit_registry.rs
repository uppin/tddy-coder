//! A bounded resource registers a named limit and its readings say how full it is.

use tddy_limits::{LimitHandle, LimitKind, LimitReading, LimitRegistry, LimitSpec};

const LANE: &str = "work_queue.query_branch_lane";

fn a_pool_limit_of(registry: &LimitRegistry, capacity: u64) -> LimitHandle {
    registry.register(LimitSpec::new(LANE, LimitKind::Pool).with_capacity(capacity))
}

fn the_reading_named(registry: &LimitRegistry, name: &str) -> Option<LimitReading> {
    registry.readings().into_iter().find(|r| r.name == name)
}

fn a_pool_reading(
    capacity: u64,
    depth: u64,
    high_water: u64,
    rejected: u64,
    dropped: u64,
) -> LimitReading {
    LimitReading {
        name: LANE.to_string(),
        kind: LimitKind::Pool,
        labels: Vec::new(),
        capacity: Some(capacity),
        depth,
        high_water,
        rejected_total: rejected,
        dropped_total: dropped,
    }
}

#[test]
fn a_registered_limit_reads_its_capacity_depth_and_counters() {
    // Given a pool of four permits
    let registry = LimitRegistry::new();
    let lane = a_pool_limit_of(&registry, 4);

    // When two jobs run, one is refused and one accepted item is discarded
    let _first = lane.enter();
    let _second = lane.enter();
    lane.record_rejected();
    lane.record_dropped();

    // Then
    assert_eq!(
        the_reading_named(&registry, LANE),
        Some(a_pool_reading(4, 2, 2, 1, 1))
    );
}

#[test]
fn the_high_water_mark_keeps_the_deepest_depth_seen() {
    // Given
    let registry = LimitRegistry::new();
    let lane = a_pool_limit_of(&registry, 4);

    // When three jobs run at once and then all finish
    let jobs = [lane.enter(), lane.enter(), lane.enter()];
    drop(jobs);

    // Then
    assert_eq!(
        the_reading_named(&registry, LANE),
        Some(a_pool_reading(4, 0, 3, 0, 0))
    );
}

#[test]
fn set_depth_reports_a_size_the_resource_measures_itself() {
    // Given a map of pending calls
    let registry = LimitRegistry::new();
    let pending = registry.register(LimitSpec::new("rpc.client.pending", LimitKind::Pending));

    // When it reports seven entries, then five
    pending.set_depth(7);
    pending.set_depth(5);

    // Then
    let reading = pending.reading();
    assert_eq!((reading.depth, reading.high_water), (5, 7));
}

#[test]
fn dropping_the_last_handle_removes_the_limit_from_the_readings() {
    // Given a limit held by two clones of its handle
    let registry = LimitRegistry::new();
    let lane = a_pool_limit_of(&registry, 4);
    let clone = lane.clone();

    // When the first clone goes, the limit is still there; when the last goes, it is not
    drop(lane);
    let while_held = the_reading_named(&registry, LANE).is_some();
    drop(clone);

    // Then
    assert!(while_held, "a limit with a live handle is reported");
    assert_eq!(the_reading_named(&registry, LANE), None);
}

#[test]
fn two_registries_never_see_each_others_limits() {
    // Given
    let ours = LimitRegistry::new();
    let theirs = LimitRegistry::new();
    let _lane = a_pool_limit_of(&ours, 4);

    // When
    let their_names: Vec<String> = theirs.readings().into_iter().map(|r| r.name).collect();

    // Then
    assert_eq!(their_names, Vec::<String>::new());
    assert!(the_reading_named(&ours, LANE).is_some());
}

#[test]
fn an_in_flight_guard_lowers_the_depth_when_dropped() {
    // Given one job in flight
    let registry = LimitRegistry::new();
    let lane = a_pool_limit_of(&registry, 4);
    let job = lane.enter();
    let during = lane.reading().depth;

    // When the job ends
    drop(job);

    // Then
    assert_eq!((during, lane.reading().depth), (1, 0));
}

#[test]
fn a_limit_carries_its_labels_into_its_reading() {
    // Given
    let registry = LimitRegistry::new();
    let _outbox = registry.register(
        LimitSpec::new("livekit.room_outbox", LimitKind::Queue).with_label("room", "session"),
    );

    // When
    let reading = the_reading_named(&registry, "livekit.room_outbox");

    // Then
    assert_eq!(
        reading.map(|r| (r.kind.as_str(), r.labels)),
        Some(("queue", vec![("room".to_string(), "session".to_string())]))
    );
}
