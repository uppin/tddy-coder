//! `#queue-truth` 3/12: GitHub is asked to open a draft only when a draft is meant.

use pretty_assertions::assert_eq;
use tddy_github::pr_api::create_pr_payload;

fn payload_of(draft: bool) -> serde_json::Value {
    let payload = create_pr_payload("feature/x", "master", "the title", "the body", draft);
    serde_json::from_str(&payload).unwrap()
}

#[test]
fn a_draft_is_opened_with_the_draft_flag() {
    assert_eq!(payload_of(true)["draft"], serde_json::json!(true));
}

#[test]
fn a_ready_pr_is_opened_without_it() {
    assert_eq!(payload_of(false).get("draft"), None);
}

#[test]
fn the_pr_carries_its_head_base_title_and_body() {
    assert_eq!(
        payload_of(true),
        serde_json::json!({
            "head": "feature/x",
            "base": "master",
            "title": "the title",
            "body": "the body",
            "draft": true,
        })
    );
}
