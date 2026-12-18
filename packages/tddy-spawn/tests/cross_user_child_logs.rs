//! Cross-user child log directory contract (`#supervised-rpi5 4/5`):
//! spawning `tddy-coder` for another OS user writes child log config under daemon-owned
//! `<tddy_data_dir>/sessions/<session_id>/logs` rather than inside the user's repository.

use std::path::{Path, PathBuf};

use tddy_spawn::spawner::child_logs_base_dir;

#[test]
fn cross_user_spawn_places_child_logs_under_tddy_data_dir_instead_of_repo() {
    // Given a daemon data directory, a user's repo path, and a session id
    let tddy_data_dir = Path::new("/var/lib/tddy");
    let repo_path = Path::new("/home/mantas/repos/demo");
    let session_id = "01a2-session";

    // When resolving the child logs base dir for a cross-user spawn (`same_user = false`)
    let cross_user_dir = child_logs_base_dir(tddy_data_dir, repo_path, session_id, false);
    let same_user_dir = child_logs_base_dir(tddy_data_dir, repo_path, session_id, true);

    // Then same-user keeps `<repo>/tmp/logs` while cross-user uses `<tddy_data_dir>/sessions/<id>/logs`
    assert_eq!(
        same_user_dir,
        PathBuf::from("/home/mantas/repos/demo/tmp/logs")
    );
    assert_eq!(
        cross_user_dir,
        PathBuf::from("/var/lib/tddy/sessions/01a2-session/logs")
    );
    assert!(
        !cross_user_dir.starts_with(repo_path),
        "cross-user child logs must never write under the user's repo: {}",
        cross_user_dir.display()
    );
}
