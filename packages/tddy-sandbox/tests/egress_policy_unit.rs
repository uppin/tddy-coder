//! Unit tests: the egress policy — which hosts a jail may reach, and its spelling on the runner's
//! command line.
//!
//! The policy's shape, its one matching rule and its runner argument live in the interface
//! (`tddy-sandbox/api`); these tests reach them through this crate's re-exports, where they have
//! always lived.

use tddy_sandbox::{EgressPolicy, HostPattern};

fn a_policy_of(patterns: &[(&str, u16)]) -> EgressPolicy {
    EgressPolicy::Hosts(
        patterns
            .iter()
            .map(|(host, port)| HostPattern::new(*host, *port))
            .collect(),
    )
}

#[test]
fn an_exact_host_is_admitted_on_its_port_and_no_other_host_is() {
    // Given
    let policy = a_policy_of(&[("api.anthropic.com", 443)]);

    // When / Then
    assert!(policy.admits("api.anthropic.com", 443));
    assert!(!policy.admits("api.openai.com", 443));
}

#[test]
fn a_host_is_admitted_only_on_the_port_it_was_declared_with() {
    // Given
    let policy = a_policy_of(&[("registry.example.com", 8443)]);

    // When / Then
    assert!(policy.admits("registry.example.com", 8443));
    assert!(!policy.admits("registry.example.com", 443));
}

#[test]
fn a_host_declared_without_a_port_is_admitted_on_443_only() {
    // Given — the 443 default is applied when the tool file is read
    let policy = a_policy_of(&[("statsig.anthropic.com", 443)]);

    // When / Then
    assert!(policy.admits("statsig.anthropic.com", 443));
    assert!(!policy.admits("statsig.anthropic.com", 80));
}

#[test]
fn a_wildcard_admits_subdomains_at_any_depth_and_not_the_apex() {
    // Given
    let policy = a_policy_of(&[("*.statsig.com", 443)]);

    // When / Then
    assert!(policy.admits("api.statsig.com", 443));
    assert!(policy.admits("a.b.statsig.com", 443));
    assert!(!policy.admits("statsig.com", 443));
    assert!(!policy.admits("evilstatsig.com", 443));
}

#[test]
fn hosts_compare_case_insensitively() {
    // Given
    let policy = a_policy_of(&[("api.anthropic.com", 443), ("*.statsig.com", 443)]);

    // When / Then
    assert!(policy.admits("API.Anthropic.COM", 443));
    assert!(policy.admits("Featuregates.STATSIG.com", 443));
}

#[test]
fn an_ipv4_literal_admits_only_itself() {
    // Given
    let policy = a_policy_of(&[("127.0.0.1", 8080)]);

    // When / Then
    assert!(policy.admits("127.0.0.1", 8080));
    assert!(!policy.admits("127.0.0.2", 8080));
    assert!(!policy.admits("localhost", 8080));
}

#[test]
fn an_empty_host_list_admits_nothing() {
    // Given
    let policy = a_policy_of(&[]);

    // When / Then
    assert!(!policy.admits("api.anthropic.com", 443));
}

#[test]
fn a_host_policy_round_trips_through_the_runner_arg() {
    // Given
    let policy = a_policy_of(&[("api.anthropic.com", 443), ("*.statsig.com", 8443)]);

    // When
    let arg = policy.to_runner_arg();

    // Then
    assert_eq!(arg, "hosts:api.anthropic.com:443,*.statsig.com:8443");
    assert_eq!(EgressPolicy::from_runner_arg(&arg), Ok(policy));
}

#[test]
fn a_runner_arg_that_names_no_policy_is_refused() {
    // Given / When
    let refused = EgressPolicy::from_runner_arg("everything").unwrap_err();

    // Then
    assert_eq!(
        refused.to_string(),
        "egress policy `everything`: expected `none`, `any` or `hosts:<host:port>,…`"
    );
}
