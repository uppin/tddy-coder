//! The item-state file a Coder-target session writes (`#queue-truth` 5/12).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::BadgeTone;
use tddy_changeset_format::target_item_state::{
    parse_target_state, TargetSignal, TargetStateError, TargetStateFile,
};

#[test]
fn a_state_file_reads_as_its_signals() {
    let text = r#"{"version":1,"written_at_unix_ms":1798800000000,"signals":[{"key":"report.status","text":"green","tone":"success"}]}"#;

    assert_eq!(
        parse_target_state(text),
        Ok(TargetStateFile {
            version: 1,
            written_at_unix_ms: 1_798_800_000_000,
            signals: vec![TargetSignal {
                key: "report.status".to_string(),
                text: "green".to_string(),
                tone: BadgeTone::Success,
            }],
        })
    );
}

#[test]
fn a_state_file_of_an_unknown_version_is_refused_loudly() {
    let refused = parse_target_state(r#"{"version":2,"written_at_unix_ms":0,"signals":[]}"#);

    assert_eq!(refused, Err(TargetStateError::UnknownVersion(2)));
    assert!(refused.unwrap_err().to_string().contains("version 2"));
}

#[test]
fn a_file_that_is_not_the_format_is_refused() {
    assert!(matches!(
        parse_target_state("not json"),
        Err(TargetStateError::Malformed(_))
    ));
}
