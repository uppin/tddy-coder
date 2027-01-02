use tddy_changeset::api::session_github_source::{
    read_session_github_source_on, write_session_github_source_on, SessionGithubSource,
    SESSION_GITHUB_SOURCE_FILENAME,
};

#[test]
fn a_session_whose_start_named_no_source_reads_as_none() {
    // Given a session directory holding no source record
    let session_dir = tempfile::tempdir().unwrap();

    // When its source is read
    let source = read_session_github_source_on(&tddy_fs_testing::DiskFs, session_dir.path())
        .expect("an absent record reads");

    // Then there is none, and the host's project row decides
    assert_eq!(source, None);
}

#[test]
fn a_recorded_source_survives_a_write_and_a_read() {
    // Given a session started naming Local gh
    let session_dir = tempfile::tempdir().unwrap();
    write_session_github_source_on(
        &tddy_fs_testing::DiskFs,
        session_dir.path(),
        SessionGithubSource::LocalGh,
    )
    .expect("the source is recorded");

    // When its source is read
    let source = read_session_github_source_on(&tddy_fs_testing::DiskFs, session_dir.path())
        .expect("the record reads");

    // Then it is Local gh
    assert_eq!(source, Some(SessionGithubSource::LocalGh));
}

#[test]
fn the_record_is_kept_beside_the_session_metadata_and_never_inside_it() {
    // Given a session started naming Local gh
    let session_dir = tempfile::tempdir().unwrap();
    write_session_github_source_on(
        &tddy_fs_testing::DiskFs,
        session_dir.path(),
        SessionGithubSource::LocalGh,
    )
    .expect("the source is recorded");

    // When the session directory is listed
    let mut names: Vec<String> = std::fs::read_dir(session_dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();

    // Then the record is its own file, and `.session.yaml` was not written
    assert_eq!(names, [SESSION_GITHUB_SOURCE_FILENAME]);
}
