//! `#queue-truth` 2/12: GitHub is asked to merge the way the merge names.

use pretty_assertions::assert_eq;
use tddy_github::pr_api::merge_request_body;

#[test]
fn merge_pr_with_sends_the_chosen_method() {
    let body_of = |method: &str| -> serde_json::Value {
        serde_json::from_str(&merge_request_body(method).expect("a method GitHub knows")).unwrap()
    };

    assert_eq!(
        ["squash", "merge", "rebase"].map(|m| body_of(m)["merge_method"].clone()),
        ["squash", "merge", "rebase"].map(serde_json::Value::from)
    );
}

#[test]
fn a_method_github_does_not_know_is_refused_before_anything_is_sent() {
    let refused = merge_request_body("fast-forward");

    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.to_string().contains("fast-forward")),
        "{refused:?}"
    );
}
