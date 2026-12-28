//! Watching `users.yaml` (`#agent-tools` 31/32): a saved edit reaches the supervisor without a
//! restart of its own.
//!
//! Each change is re-read through [`UsersFile::load`] — the same trust and shape checks as at
//! start-up. A valid file becomes the current mapping and is reported to [`UsersWatchSink::changed`],
//! which rebuilds the per-user listeners and restarts `tddy-daemon`
//! ([`crate::supervisor::Supervisor::apply_users_change`]). An invalid one is reported to
//! [`UsersWatchSink::refused`] and logged, and the mapping in force stays as it was: a typo must
//! never take every user's socket away.
//!
//! A **blank** file is not an edit while the supervisor runs: it is what a save that truncates and
//! then writes (`cp`, a shell redirect, an editor writing in place) leaves for an instant, and
//! applying it would drop every user's listener and restart the daemon before the real content
//! arrives. The watch keeps the running mapping, reports nothing and logs a warning; the save's own
//! write is the next event and carries the content. An operator who means *no users* writes `[]`.
//! (At start-up a blank file is still an empty mapping: nothing is mid-write then.)
//!
//! Built on the `notify` crate (approved 2026-11-07). The watch is on the file's directory, so an
//! editor's write-to-temporary-then-rename is seen as the change it is.

use std::path::{Path, PathBuf};

use std::sync::{Arc, Mutex};

use crate::error::ConfigError;
use crate::users_file::UsersFile;

/// Where a watch reports what it read.
pub trait UsersWatchSink: Send + Sync + 'static {
    /// `users.yaml` changed and the new mapping is valid; it is now the current one.
    fn changed(&self, next: &UsersFile);
    /// `users.yaml` changed but was refused; the current mapping is unchanged.
    fn refused(&self, why: &ConfigError);
}

/// A running watch on one `users.yaml`. Dropping it stops the watch.
pub struct UsersWatch {
    path: PathBuf,
    current: Arc<Mutex<UsersFile>>,
    #[cfg(test)]
    sink: Arc<dyn UsersWatchSink>,
    #[cfg(test)]
    watched_path: PathBuf,
    _watcher: notify::RecommendedWatcher,
}

impl UsersWatch {
    /// Start watching `path`, with `initial` — the mapping loaded at start-up — as the current one.
    pub fn spawn(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        path: &Path,
        initial: UsersFile,
        sink: Arc<dyn UsersWatchSink>,
    ) -> anyhow::Result<UsersWatch> {
        use notify::Watcher;

        let current = Arc::new(Mutex::new(initial));
        // Canonical, so the paths events carry (which the OS resolves) compare equal to it. The
        // file was just loaded, so failing to resolve it is an error, not a path to guess at.
        let watched_path = fs.canonicalize(path).map_err(|error| {
            anyhow::anyhow!("cannot resolve users.yaml at {}: {error}", path.display())
        })?;
        let callback_path = watched_path.clone();
        let callback_fs = std::sync::Arc::clone(&fs);
        #[cfg(test)]
        let (test_sink, test_path) = (Arc::clone(&sink), watched_path.clone());
        let callback_current = Arc::clone(&current);
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let event = match event {
                    Ok(event) => event,
                    Err(error) => {
                        log::warn!(
                            target: "tddy_supervisor::users_watch",
                            "watching {} failed: {error}",
                            callback_path.display()
                        );
                        return;
                    }
                };
                // `notify`'s inotify watch reports a file being opened, and
                // checking an edit opens the file — acting on an access event
                // would make every check trigger the next one, forever.
                if matches!(event.kind, notify::EventKind::Access(_)) {
                    return;
                }
                let touches_the_file = event.paths.is_empty()
                    || event
                        .paths
                        .iter()
                        .any(|candidate| candidate == &callback_path);
                if !touches_the_file {
                    return;
                }
                // A save may be observed mid-write; retry briefly (bounded) before refusing it.
                on_users_event(&callback_fs, &sink, &callback_path, &callback_current);
            })?;
        let directory = watched_path.parent().ok_or_else(|| {
            anyhow::anyhow!(
                "users.yaml path {} has no directory to watch",
                path.display()
            )
        })?;
        watcher.watch(directory, notify::RecursiveMode::NonRecursive)?;
        Ok(UsersWatch {
            path: path.to_path_buf(),
            current,
            #[cfg(test)]
            sink: test_sink,
            #[cfg(test)]
            watched_path: test_path,
            _watcher: watcher,
        })
    }

    /// The file being watched.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Handle one file event now, on this thread — what the watcher's callback does when notified.
    #[cfg(test)]
    fn react_to_an_event(&self) {
        on_users_event(
            &tddy_fs_testing::disk_fs(),
            &self.sink,
            &self.watched_path,
            &self.current,
        );
    }

    /// The mapping in force: the last valid one read.
    pub fn current(&self) -> UsersFile {
        self.current
            .lock()
            .expect("users watch lock poisoned")
            .clone()
    }
}

fn on_users_event(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sink: &Arc<dyn UsersWatchSink>,
    callback_path: &Path,
    callback_current: &Arc<Mutex<UsersFile>>,
) {
    let loaded = reload_settled(fs, callback_path);
    match loaded {
        Ok(Reloaded::Blank) => {
            log::warn!(
                target: "tddy_supervisor::users_watch",
                "users.yaml is blank: taken as a save in progress, keeping the running mapping \
                 (write `[]` to map no users)"
            );
        }
        Ok(Reloaded::Mapping(next)) => {
            let changed = {
                let mut current = callback_current.lock().expect("users watch lock poisoned");
                if *current == next {
                    false
                } else {
                    *current = next.clone();
                    true
                }
            };
            if changed {
                sink.changed(&next);
            }
        }
        Err(why) => {
            log::warn!(
                target: "tddy_supervisor::users_watch",
                "refusing a users.yaml edit, keeping the running mapping: {why}"
            );
            sink.refused(&why);
        }
    }
}

/// What one read of `users.yaml` found.
enum Reloaded {
    /// Text that parsed and validated.
    Mapping(UsersFile),
    /// Nothing but whitespace: a save in progress, not a mapping.
    Blank,
}

fn reload_once(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> Result<Reloaded, ConfigError> {
    let yaml = UsersFile::read_trusted_on(fs, path)?;
    if yaml.trim().is_empty() {
        return Ok(Reloaded::Blank);
    }
    UsersFile::from_yaml(&yaml).map(Reloaded::Mapping)
}

fn reload_settled(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    callback_path: &Path,
) -> Result<Reloaded, ConfigError> {
    let mut loaded = reload_once(&**fs, callback_path);
    for _ in 0..5 {
        if loaded.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        loaded = reload_once(&**fs, callback_path);
    }
    loaded
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// How long a saved edit may take to be reported: file events are delivered asynchronously.
    const A_CHANGE_IS_SEEN_WITHIN: Duration = Duration::from_secs(10);

    #[derive(Debug)]
    enum Seen {
        Changed(UsersFile),
        Refused(String),
    }

    struct Recording(Mutex<mpsc::Sender<Seen>>);

    impl UsersWatchSink for Recording {
        fn changed(&self, next: &UsersFile) {
            let _ = self.0.lock().unwrap().send(Seen::Changed(next.clone()));
        }
        fn refused(&self, why: &ConfigError) {
            let _ = self
                .0
                .lock()
                .unwrap()
                .send(Seen::Refused(why.message.clone()));
        }
    }

    struct AWatchedFile {
        _directory: tempfile::TempDir,
        path: PathBuf,
        watch: UsersWatch,
        seen: mpsc::Receiver<Seen>,
    }

    impl AWatchedFile {
        fn mapping(yaml: &str) -> AWatchedFile {
            let directory = tempfile::TempDir::new().expect("create a directory");
            let path = directory.path().join("users.yaml");
            the_file_now_says(&path, yaml);
            let initial = UsersFile::from_yaml(yaml).expect("the initial mapping is valid");
            let (sender, seen) = mpsc::channel();
            let watch = UsersWatch::spawn(
                tddy_fs_testing::disk_fs(),
                &path,
                initial,
                Arc::new(Recording(Mutex::new(sender))),
            )
            .expect("start the watch");
            AWatchedFile {
                _directory: directory,
                path,
                watch,
                seen,
            }
        }

        fn is_saved_as(&self, yaml: &str) -> &Self {
            the_file_now_says(&self.path, yaml);
            self
        }

        fn next_report(&self) -> Seen {
            self.seen
                .recv_timeout(A_CHANGE_IS_SEEN_WITHIN)
                .expect("the watch reported nothing for a saved edit")
        }
    }

    /// Save `yaml` the way an editor does: into a sibling file, then renamed over `users.yaml`, so
    /// no reader ever sees a half-written one. A save that truncates in place has its own test.
    fn the_file_now_says(path: &Path, yaml: &str) {
        let sibling = path.with_extension("yaml.saving");
        std::fs::write(&sibling, yaml).expect("write the new users.yaml");
        std::fs::set_permissions(&sibling, std::fs::Permissions::from_mode(0o644))
            .expect("narrow users.yaml");
        std::fs::rename(&sibling, path).expect("replace users.yaml");
    }

    /// What a reader sees between a save's truncate and its write: the file, empty.
    fn the_file_is_truncated_mid_save(path: &Path) {
        std::fs::File::create(path).expect("truncate users.yaml");
    }

    const ALICE: &str = "- {github_user: a, os_user: alice}\n";
    const ALICE_AND_CAROL: &str =
        "- {github_user: a, os_user: alice}\n- {github_user: c, os_user: carol}\n";
    const A_MAPPING_TO_ROOT: &str = "- {github_user: a, os_user: root}\n";

    #[test]
    fn a_saved_edit_becomes_the_current_mapping_and_is_reported() {
        // Given a watch on a mapping of alice
        let file = AWatchedFile::mapping(ALICE);

        // When carol is added
        let report = file.is_saved_as(ALICE_AND_CAROL).next_report();

        // Then the new mapping is reported and is the one in force
        let expected = UsersFile::from_yaml(ALICE_AND_CAROL).unwrap();
        assert!(
            matches!(&report, Seen::Changed(next) if *next == expected),
            "got {report:?}"
        );
        assert_eq!(file.watch.current(), expected);
    }

    #[test]
    fn an_invalid_edit_is_refused_once_not_in_a_self_retriggering_loop() {
        // Given a watch on a mapping of alice
        let file = AWatchedFile::mapping(ALICE);

        // When the file is saved mapping a login to root, the refusal is reported
        let report = file.is_saved_as(A_MAPPING_TO_ROOT).next_report();
        assert!(
            matches!(&report, Seen::Refused(why) if why.contains("root")),
            "got {report:?}"
        );

        // Then re-reading the file to check it must not re-trigger the watch:
        // the reload opens the file, and that open must not be treated as
        // another edit. One save may legitimately be reported a handful of
        // times (several filesystem events for one write), so first let
        // those settle — then require silence. A watch that re-fires on its
        // own reads never goes quiet: it reports the same refusal forever
        // (and spins a core doing it).
        let settle_deadline = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < settle_deadline {
            if file.seen.recv_timeout(Duration::from_millis(500)).is_err() {
                break;
            }
        }
        assert!(
            file.seen.recv_timeout(Duration::from_secs(1)).is_err(),
            "the watch kept reporting after one invalid save: it is re-triggering itself"
        );
    }

    #[test]
    fn a_blank_file_seen_mid_save_is_not_applied() {
        // Given a watch on a mapping of alice, and the file as a truncating save leaves it
        let file = AWatchedFile::mapping(ALICE);
        the_file_is_truncated_mid_save(&file.path);

        // When the watch reacts to the truncation
        file.watch.react_to_an_event();

        // Then nothing is reported and alice's mapping stays in force
        assert!(
            file.seen.try_recv().is_err(),
            "a blank file was reported as an edit"
        );
        assert_eq!(file.watch.current(), UsersFile::from_yaml(ALICE).unwrap());
    }

    #[test]
    fn a_save_that_truncates_in_place_is_reported_as_the_new_mapping_and_nothing_else() {
        // Given a watch on a mapping of alice
        let file = AWatchedFile::mapping(ALICE);

        // When the file is saved in place: truncated, then written
        std::fs::write(&file.path, ALICE_AND_CAROL).expect("write users.yaml in place");

        // Then the first thing reported is the new mapping, never the blank file between the two
        let expected = UsersFile::from_yaml(ALICE_AND_CAROL).unwrap();
        let report = file.next_report();
        assert!(
            matches!(&report, Seen::Changed(next) if *next == expected),
            "got {report:?}"
        );
    }

    #[test]
    fn an_explicitly_empty_mapping_is_applied() {
        // Given a watch on a mapping of alice
        let file = AWatchedFile::mapping(ALICE);

        // When the file is saved as an empty list
        let report = file.is_saved_as("[]\n").next_report();

        // Then the empty mapping is reported and is the one in force
        let expected = UsersFile::from_yaml("[]").unwrap();
        assert!(
            matches!(&report, Seen::Changed(next) if *next == expected),
            "got {report:?}"
        );
        assert_eq!(file.watch.current(), expected);
    }

    #[test]
    fn an_invalid_users_yaml_edit_keeps_the_running_mapping() {
        // Given a watch on a mapping of alice
        let file = AWatchedFile::mapping(ALICE);

        // When the file is saved mapping a login to root
        let report = file.is_saved_as(A_MAPPING_TO_ROOT).next_report();

        // Then the edit is refused, naming why, and alice's mapping stays in force
        assert!(
            matches!(&report, Seen::Refused(why) if why.contains("root")),
            "got {report:?}"
        );
        assert_eq!(file.watch.current(), UsersFile::from_yaml(ALICE).unwrap());
    }
}
