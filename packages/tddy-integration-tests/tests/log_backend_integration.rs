//! Integration tests for log_backend: redirect_debug_output and resolve_log_defaults.
//!
//! These tests touch global logger state (DEBUG_OUTPUT_FILE). The #[serial] attribute
//! ensures they run one at a time to avoid races when one test's redirect overwrites another's.

use serial_test::serial;
use tddy_core::{redirect_debug_output, resolve_log_defaults};

#[test]
#[serial]
fn resolve_log_defaults_returns_conversation_path_when_none() {
    // Given
    // A directory of its own per run, so parallel runs of this binary never share one.
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().to_path_buf();

    // When
    let result = resolve_log_defaults(
        std::sync::Arc::new(tddy_fs::DiskFs),
        None,
        None::<&std::path::Path>,
        &tmp,
    );

    // Then
    assert!(
        result.is_some(),
        "should return Some when conversation_output is None"
    );
    let path = result.unwrap();
    assert_eq!(
        path,
        tmp.join("logs").join("conversation.jsonl"),
        "path should be session_dir/logs/conversation.jsonl"
    );
    assert!(tmp.join("logs").is_dir(), "logs dir should be created");
    assert_eq!(
        log::max_level(),
        log::LevelFilter::Debug,
        "resolve_log_defaults should bump log level to Debug when no explicit debug_output_path"
    );
}

#[test]
#[serial]
fn resolve_log_defaults_returns_explicit_path_when_set() {
    // Given
    // A directory of its own per run, so parallel runs of this binary never share one.
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().to_path_buf();

    let explicit = tmp.join("custom.jsonl");

    // When
    let result = resolve_log_defaults(
        std::sync::Arc::new(tddy_fs::DiskFs),
        Some(explicit.clone()),
        None::<&std::path::Path>,
        &tmp,
    );

    // Then
    assert_eq!(
        result,
        Some(explicit),
        "should return explicit path when set"
    );
}

#[test]
#[serial]
fn redirect_debug_output_writes_to_file() {
    // Given
    // A directory of its own per run, so parallel runs of this binary never share one.
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().to_path_buf();

    let log_file = tmp.join("debug.log");
    tddy_core::init_tddy_logger_legacy(std::sync::Arc::new(tddy_fs::DiskFs), true, None, None);
    redirect_debug_output(std::sync::Arc::new(tddy_fs::DiskFs), &log_file);

    log::debug!("test redirect message");

    let content = std::fs::read_to_string(&log_file).unwrap_or_default();

    // Then
    assert!(
        content.contains("test redirect message"),
        "log should be written to file, got: {}",
        content
    );
}
