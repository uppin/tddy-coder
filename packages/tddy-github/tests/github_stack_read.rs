//! GitHub's registered stacks read over REST (`#pr-groups` 1/5). The fixture is a real
//! `GET repos/uppin/tddy-coder/stacks/1105` answer (2026-12-03), trimmed to the fields read.

use pretty_assertions::assert_eq;
use tddy_github::stacks::{parse_stack, parse_stack_list, GithubStack, StackPull};

const STACK_1105: &str = include_str!("fixtures/stack_1105.json");

fn pull(number: u64, head_branch: &str, head_sha: &str) -> StackPull {
    StackPull {
        number,
        head_branch: head_branch.to_string(),
        head_sha: head_sha.to_string(),
        url: format!("https://github.com/uppin/tddy-coder/pull/{number}"),
    }
}

fn stack_1105() -> GithubStack {
    GithubStack {
        number: 1105,
        base_ref: "master".to_string(),
        open: true,
        pulls: vec![
            pull(
                1102,
                "fix/remote-session-ssh-key-resolution",
                "4f5fdfa1d9e8f7461b47a9e1e66574afbb650f97",
            ),
            pull(
                1103,
                "feature/target-key/forward-agent-checkbox",
                "ecfe6c7745e2c48e6c14d5b55eb247eca5db15f0",
            ),
            pull(
                1104,
                "feature/target-key/key-passphrase",
                "795281a3e0241d6f68b282fca3c0b9722d257c3f",
            ),
        ],
    }
}

#[test]
fn a_stack_response_parses_into_its_pulls_bottom_first() {
    // Given — GitHub's answer for stack #1105

    // When
    let stack = parse_stack(STACK_1105).expect("a stack body parses");

    // Then
    assert_eq!(stack, stack_1105());
}

#[test]
fn a_stack_listing_for_a_member_pr_parses_into_that_stack() {
    // Given — the listing `stacks?pull_request=1102` answers: an array holding stack #1105
    let listing = format!("[{STACK_1105}]");

    // When
    let stacks = parse_stack_list(&listing).expect("a listing parses");

    // Then
    assert_eq!(stacks, vec![stack_1105()]);
}

#[test]
fn a_pull_in_no_stack_lists_no_stack() {
    // Given — the listing for a PR that belongs to no stack
    let listing = "[]";

    // When
    let stacks = parse_stack_list(listing).expect("an empty listing parses");

    // Then
    assert_eq!(stacks, Vec::<GithubStack>::new());
}

#[test]
fn a_body_that_is_not_a_stack_is_refused() {
    // Given
    let body = r#"{"message":"Not Found"}"#;

    // When
    let parsed = parse_stack(body);

    // Then
    assert!(parsed.is_err(), "a 404 body is not a stack: {parsed:?}");
}
