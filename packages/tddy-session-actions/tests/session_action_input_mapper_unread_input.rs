//! An input mapper may exit without reading the action input on its stdin. Its exit status decides
//! the result all the same; the unwritten input is not an error of its own.
//!
//! The input is far larger than a pipe buffer and the mappers never read it, so the write to their
//! stdin fails with a broken pipe on every run, whether they exit before it starts or during it.

use std::collections::HashMap;

use serde_json::{json, Value};
use tddy_session_actions::session_action_pipeline::{
    run_input_mapper_for_envelope, SessionActionPipelineError,
};

const BYTES_BEYOND_ANY_PIPE_BUFFER: usize = 4 * 1024 * 1024;

fn an_input_larger_than_the_pipe_buffer() -> Value {
    json!({ "payload": "x".repeat(BYTES_BEYOND_ANY_PIPE_BUFFER) })
}

fn a_mapper_that_never_reads_and_runs(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

#[test]
fn a_mapper_that_fails_without_reading_its_input_reports_its_exit_code_and_stderr() {
    // Given
    let mapper = a_mapper_that_never_reads_and_runs("echo 'mapper gave up' >&2; exit 7");
    let input = an_input_larger_than_the_pipe_buffer();

    // When
    let result = run_input_mapper_for_envelope(&mapper, &input, &HashMap::new());

    // Then
    match result {
        Err(SessionActionPipelineError::InputMapperFailed { exit_code, stderr }) => {
            assert_eq!((exit_code, stderr.as_str()), (7, "mapper gave up\n"));
        }
        other => panic!("expected InputMapperFailed; got {other:?}"),
    }
}

#[test]
fn a_mapper_that_succeeds_without_reading_its_input_yields_its_envelope() {
    // Given
    let mapper = a_mapper_that_never_reads_and_runs(r#"echo '{"args":["run"],"env":{}}'"#);
    let input = an_input_larger_than_the_pipe_buffer();

    // When
    let result = run_input_mapper_for_envelope(&mapper, &input, &HashMap::new());

    // Then
    let envelope = result.expect("the mapper exited 0 with a valid envelope");
    assert_eq!(envelope, (vec!["run".to_string()], HashMap::new()));
}
