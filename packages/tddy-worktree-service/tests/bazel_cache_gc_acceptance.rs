//! What `bazel_cache_gc.sh` deletes, and what it leaves: run as the daemon and the streak skills run it, over a
//! temporary home, with stand-ins for `bazel`, `ps`, `df` and `sleep`. No real Bazel and no real
//! cache is involved.

mod bazel_cache_support;

use std::time::Duration;

use bazel_cache_support::{ABazelHost, HOUR, MINUTE};
use pretty_assertions::assert_eq;

// --- release: the worktree that was removed or cleared ---

#[test]
fn releasing_a_removed_worktree_deletes_its_output_base_and_no_other() {
    // Given a removed worktree and one still there, each with an output base
    let host = ABazelHost::new();
    let removed = host.a_removed_worktree("removed");
    let kept = host.a_worktree("kept");
    let removed_base = host.an_output_base_of(&removed);
    let kept_base = host.an_output_base_of(&kept);

    // When
    host.gc(&["release", removed.to_str().unwrap()]).succeeded();

    // Then
    assert_eq!((removed_base.exists(), kept_base.exists()), (false, true));
}

#[test]
fn releasing_a_cleared_worktree_deletes_its_output_base_while_the_worktree_stays() {
    // Given a worktree that was cleared, not removed
    let host = ABazelHost::new();
    let cleared = host.a_worktree("cleared");
    let base = host.an_output_base_of(&cleared);

    // When
    host.gc(&["release", cleared.to_str().unwrap()]).succeeded();

    // Then
    assert_eq!((base.exists(), cleared.exists()), (false, true));
}

#[test]
fn releasing_a_worktree_stops_its_idle_bazel_server_first() {
    // Given an idle server on the removed worktree's output base
    let host = ABazelHost::new();
    let removed = host.a_removed_worktree("removed");
    let base = host.an_output_base_of(&removed);
    host.a_bazel_server_on(&base, 4242);

    // When
    host.gc(&["release", removed.to_str().unwrap()]).succeeded();

    // Then the server was asked to stop, without waiting for a build, and the output base is gone
    assert_eq!(
        host.bazel_calls(),
        vec![format!(
            "--nohome_rc --output_base={} --noblock_for_lock shutdown",
            base.display()
        )]
    );
    assert!(!base.exists());
}

#[test]
fn releasing_a_worktree_leaves_the_output_base_of_a_running_build() {
    // Given a server that is building
    let host = ABazelHost::new();
    let removed = host.a_removed_worktree("removed");
    let base = host.an_output_base_of(&removed);
    host.a_busy_bazel_server_on(&base, 4242);

    // When
    let report = host.gc(&["release", removed.to_str().unwrap()]).succeeded();

    // Then
    assert!(base.exists());
    assert!(report.contains("kept"), "says what it kept: {report}");
}

#[test]
fn releasing_a_worktree_bazel_never_built_in_does_nothing() {
    let host = ABazelHost::new();
    let removed = host.a_removed_worktree("removed");

    let report = host.gc(&["release", removed.to_str().unwrap()]).succeeded();

    assert_eq!(report, "");
}

#[test]
fn a_worktree_whose_name_starts_with_the_released_one_keeps_its_output_base() {
    // Given `node` removed beside `node-2`
    let host = ABazelHost::new();
    let removed = host.a_removed_worktree("node");
    let neighbour = host.a_worktree("node-2");
    let base = host.an_output_base_of(&neighbour);

    // When
    host.gc(&["release", removed.to_str().unwrap()]).succeeded();

    // Then
    assert!(base.exists());
}

// --- sweep: output bases nobody owns any more ---

#[test]
fn a_sweep_deletes_the_output_base_of_a_workspace_that_is_gone() {
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_removed_worktree("gone"));

    host.gc(&["sweep"]).succeeded();

    assert!(!base.exists());
}

#[test]
fn a_sweep_never_touches_the_output_base_of_an_existing_worktree() {
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_worktree("in-use"));

    host.gc(&["sweep"]).succeeded();

    assert!(base.join("execroot/out").exists());
}

#[test]
fn a_sweep_leaves_an_orphan_whose_bazel_server_still_runs() {
    // Given an orphan with an idle server
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_removed_worktree("gone"));
    host.a_bazel_server_on(&base, 4242);

    // When
    host.gc(&["sweep"]).succeeded();

    // Then neither the output base nor the server was touched
    assert_eq!((base.exists(), host.bazel_calls()), (true, vec![]));
}

#[test]
fn a_sweep_deletes_an_orphan_whose_servers_pid_now_belongs_to_another_process() {
    // Given a pid file naming a process that is no Bazel server of this output base
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_removed_worktree("gone"));
    host.a_server_pid_reused_by(&base, 4242, "/usr/bin/vim notes.txt");

    // When
    host.gc(&["sweep"]).succeeded();

    // Then
    assert!(!base.exists());
}

#[test]
fn a_sweep_deletes_directories_bazel_made_read_only() {
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_removed_worktree("gone"));
    host.a_read_only_directory_in(&base);

    host.gc(&["sweep"]).succeeded();

    assert_eq!(host.output_bases_on_disk(), Vec::<String>::new());
}

#[test]
fn a_sweep_finishes_a_deletion_that_was_interrupted() {
    // Given the renamed remains of an output base whose worktree is there again
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_worktree("cleared"));
    host.an_interrupted_deletion_of(&base);

    // When
    host.gc(&["sweep"]).succeeded();

    // Then
    assert_eq!(host.output_bases_on_disk(), Vec::<String>::new());
}

#[test]
fn a_sweep_leaves_bazels_own_install_and_repository_caches() {
    let host = ABazelHost::new();
    let install = host.a_file(".cache/bazel/_bazel_dev/install/abc/A-server.jar");
    let downloads = host.a_file(".cache/bazel-repository-cache/content_addressable/x");

    host.gc(&["gc"]).succeeded();

    assert_eq!((install.exists(), downloads.exists()), (true, true));
}

// --- trim: the shared disk cache, by age ---

#[test]
fn a_trim_deletes_entries_unused_for_longer_than_the_configured_age() {
    // Given a 24 h age, and entries either side of it
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS", "24");
    let stale_result = host.a_disk_cache_entry("ac/aa/stale", 25 * HOUR);
    let stale_blob = host.a_disk_cache_entry("cas/aa/stale", 25 * HOUR);
    let recent = host.a_disk_cache_entry("cas/bb/recent", 23 * HOUR);

    // When
    host.gc(&["trim"]).succeeded();

    // Then
    assert_eq!(
        (stale_result.exists(), stale_blob.exists(), recent.exists()),
        (false, false, true)
    );
}

#[test]
fn a_trim_keeps_entries_for_two_days_unless_told_otherwise() {
    let host = ABazelHost::new();
    let past = host.a_disk_cache_entry("cas/aa/past", 49 * HOUR);
    let within = host.a_disk_cache_entry("cas/bb/within", 47 * HOUR);

    host.gc(&["trim"]).succeeded();

    assert_eq!((past.exists(), within.exists()), (false, true));
}

#[test]
fn a_trim_deletes_old_half_written_entries_too() {
    let host = ABazelHost::new();
    let abandoned = host.a_disk_cache_entry("tmp/abandoned", 49 * HOUR);
    let running = host.a_disk_cache_entry("tmp/running", Duration::ZERO);

    host.gc(&["trim"]).succeeded();

    assert_eq!((abandoned.exists(), running.exists()), (false, true));
}

#[test]
fn a_trim_below_the_free_disk_floor_keeps_only_what_is_in_current_use() {
    // Given 19 GB free under the 20 GB floor
    let host = ABazelHost::new().with_free_disk_gb(19);
    let idle = host.a_disk_cache_entry("cas/aa/idle", 20 * MINUTE);
    let in_use = host.a_disk_cache_entry("cas/bb/in-use", Duration::ZERO);

    // When
    host.gc(&["trim"]).succeeded();

    // Then
    assert_eq!((idle.exists(), in_use.exists()), (false, true));
}

#[test]
fn a_trim_at_the_free_disk_floor_goes_by_age_alone() {
    let host = ABazelHost::new().with_free_disk_gb(20);
    let entry = host.a_disk_cache_entry("cas/aa/idle", 20 * MINUTE);

    host.gc(&["trim"]).succeeded();

    assert!(entry.exists());
}

#[test]
fn a_trim_leaves_a_directory_that_is_no_bazel_disk_cache_alone() {
    // Given a cache path naming somebody's old documents
    let host = ABazelHost::new();
    let document = host.an_old_file("documents/cas/thesis.txt", 900 * HOUR);
    let host = host.with_env(
        "TDDY_BAZEL_DISK_CACHE",
        document
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_str()
            .unwrap(),
    );

    // When
    host.gc(&["trim"]).succeeded();

    // Then
    assert!(document.exists());
}

#[test]
fn an_age_that_is_no_whole_number_is_refused_before_anything_is_deleted() {
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS", "two days");
    let entry = host.a_disk_cache_entry("cas/aa/old", 900 * HOUR);

    let refusal = host.gc(&["trim"]).failed();

    assert!(entry.exists());
    assert!(
        refusal.contains("TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS"),
        "names the setting: {refusal}"
    );
}

// --- trim: the shared disk cache, by size ---

#[test]
fn a_trim_over_the_size_limit_deletes_the_least_recently_used_entries_first() {
    // Given 6 MB in a cache limited to 5 MB, none of it past the maximum age
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB", "5");
    let oldest = host.a_disk_cache_entry_of("cas/aa/oldest", 2, 40 * HOUR);
    let older = host.a_disk_cache_entry_of("cas/bb/older", 2, 20 * HOUR);
    let recent = host.a_disk_cache_entry_of("cas/cc/recent", 2, HOUR);

    // When
    host.gc(&["trim"]).succeeded();

    // Then
    assert_eq!(
        (oldest.exists(), older.exists(), recent.exists()),
        (false, true, true)
    );
}

#[test]
fn a_trim_within_the_size_limit_goes_by_age_alone() {
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB", "5");
    let older = host.a_disk_cache_entry_of("cas/aa/older", 2, 40 * HOUR);
    let recent = host.a_disk_cache_entry_of("cas/bb/recent", 2, HOUR);

    host.gc(&["trim"]).succeeded();

    assert_eq!((older.exists(), recent.exists()), (true, true));
}

#[test]
fn a_trim_over_the_size_limit_keeps_what_is_in_current_use() {
    // Given entries a running build just used, larger than the limit on their own
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB", "1");
    let idle = host.a_disk_cache_entry_of("cas/aa/idle", 2, 20 * MINUTE);
    let in_use = host.a_disk_cache_entry_of("cas/bb/in-use", 2, Duration::ZERO);

    // When
    host.gc(&["trim"]).succeeded();

    // Then
    assert_eq!((idle.exists(), in_use.exists()), (false, true));
}

#[test]
fn a_size_limit_that_is_no_whole_number_is_refused_before_anything_is_deleted() {
    let host = ABazelHost::new().with_env("TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB", "20G");
    let entry = host.a_disk_cache_entry("cas/aa/old", 900 * HOUR);

    let refusal = host.gc(&["trim"]).failed();

    assert!(entry.exists());
    assert!(
        refusal.contains("TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB"),
        "names the setting: {refusal}"
    );
}

// --- watch ---

#[test]
fn a_watch_collects_and_then_waits_five_minutes() {
    // Given a `sleep` that ends the watch at its first wait
    let host = ABazelHost::new();
    let base = host.an_output_base_of(&host.a_removed_worktree("gone"));
    let stale = host.a_disk_cache_entry("cas/aa/stale", 100 * HOUR);

    // When
    let waits = host.watch_until_its_first_wait();

    // Then
    assert_eq!(
        (base.exists(), stale.exists(), waits),
        (false, false, "300".to_string())
    );
}
