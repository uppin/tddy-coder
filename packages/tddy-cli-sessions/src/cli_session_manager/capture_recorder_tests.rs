//! A delete waits out an exit write that has already begun: the write creates its session's directory
//! when it is missing, so one that landed after the delete would bring the directory back.

use super::*;
use tddy_fs_testing::Fs as _;

const SESSION: &str = "019fb0c1-discarded-recording";

/// A session whose `main` terminal is registered for recording at `path`.
fn a_registered_recording(path: PathBuf) -> (MainRecordings, Arc<MainRecording>) {
    let recording = Arc::new(MainRecording {
        fs: tddy_fs_testing::disk_fs(),
        task_id: TaskId::new(),
        path,
        capture: Arc::new(std::sync::Mutex::new(TerminalCapture::new())),
        closed: Mutex::new(false),
    });
    let registered = HashMap::from([(SESSION.to_string(), Arc::clone(&recording))]);
    (Arc::new(RwLock::new(registered)), recording)
}

#[tokio::test]
async fn discarding_a_recording_waits_for_the_exit_write_already_under_way() {
    // Given an exit write held up behind another write of the same recording
    let sessions = tempfile::tempdir().unwrap();
    let session_dir = sessions.path().join(SESSION);
    let (recordings, recording) = a_registered_recording(session_dir.join(MAIN_CAPTURE_RECORDING));
    let earlier_write = recording.closed.lock().await;
    let mut exit_write = Box::pin(finish_main_recording(
        &recordings,
        SESSION,
        &recording.task_id,
    ));
    let still_waiting = tokio::time::timeout(Duration::ZERO, &mut exit_write).await;
    assert!(still_waiting.is_err(), "the exit write did not wait");

    // When the session is deleted: its recording is discarded, then its directory removed
    let delete = async {
        discard_main_recording(&recordings, SESSION).await;
        tddy_fs_testing::DiskFs.remove_dir_all(&session_dir)
    };
    let release = async { drop(earlier_write) };
    let ((), removed, ()) = tokio::join!(exit_write, delete, release);

    // Then the write came before the removal, and nothing brings the directory back
    removed.expect("the exit write had finished, so its directory was there to remove");
    assert!(!session_dir.exists());
    assert!(recordings.read().await.is_empty());
}

#[tokio::test]
async fn an_exit_after_its_recording_was_discarded_writes_nothing() {
    // Given a session whose recording was discarded for its delete
    let sessions = tempfile::tempdir().unwrap();
    let session_dir = sessions.path().join(SESSION);
    let (recordings, recording) = a_registered_recording(session_dir.join(MAIN_CAPTURE_RECORDING));
    discard_main_recording(&recordings, SESSION).await;

    // When its agent exits
    finish_main_recording(&recordings, SESSION, &recording.task_id).await;

    // Then its directory is not created
    assert!(!session_dir.exists());
}
