//! Explicit work-item lifecycle statuses: a typed, closed set the operator or orchestrator sets
//! (`done`, `on-hold`, `blocked` with a reason, `merged`, `closed`), which outranks every derived
//! status, survives refresh, and can be cleared back to derived.

use tddy_changeset_format::changeset::PrInternalStatus;
use tddy_work_queue_rules::internal_status::{
    apply_status_request, parse_status_request, reconcile_internal_status, ExplicitStatus,
    StatusRequest,
};

fn derived(kind: &str) -> PrInternalStatus {
    PrInternalStatus {
        kind: kind.into(),
        note: None,
        source: "derived".into(),
    }
}

fn set(kind: &str, note: Option<&str>) -> PrInternalStatus {
    match parse_status_request(kind, note).expect("an allowed kind") {
        StatusRequest::Set(status) => status,
        StatusRequest::ClearToDerived => panic!("{kind} should set, not clear"),
    }
}

#[test]
fn the_settable_set_is_exactly_done_on_hold_blocked_merged_closed() {
    let kinds: Vec<&str> = ExplicitStatus::ALL.iter().map(|s| s.kind()).collect();
    assert_eq!(kinds, ["done", "on-hold", "blocked", "merged", "closed"]);
}

#[test]
fn an_explicit_status_is_stamped_as_an_override() {
    assert_eq!(set("done", None).source, "override");
    assert_eq!(
        set("on-hold", Some("waiting on infra")).note.as_deref(),
        Some("waiting on infra")
    );
}

#[test]
fn blocked_requires_a_reason() {
    assert!(parse_status_request("blocked", None).is_err());
    assert!(parse_status_request("blocked", Some("  ")).is_err());
    assert_eq!(set("blocked", Some("needs #12")).kind, "blocked");
}

#[test]
fn an_unknown_kind_is_rejected_and_the_allowed_kinds_are_listed() {
    let err = parse_status_request("finished-ish", None).unwrap_err();
    for allowed in ["done", "on-hold", "blocked", "merged", "closed", "derived"] {
        assert!(err.contains(allowed), "`{err}` should list `{allowed}`");
    }
}

#[test]
fn a_derived_only_kind_is_not_settable() {
    for kind in [
        "needs-repoint",
        "has-conflicts",
        "ready-to-merge",
        "up-to-date",
    ] {
        assert!(
            parse_status_request(kind, None).is_err(),
            "{kind} is derived, never set"
        );
    }
}

#[test]
fn derived_clears_the_explicit_status() {
    assert_eq!(
        parse_status_request("derived", None),
        Ok(StatusRequest::ClearToDerived)
    );
}

#[test]
fn an_explicit_done_outranks_every_derived_status_on_refresh() {
    let done = set("done", None);
    for kind in ["merged", "needs-repoint", "ready-to-merge", "up-to-date"] {
        assert_eq!(reconcile_internal_status(Some(&done), derived(kind)), done);
    }
}

#[test]
fn clearing_drops_the_override_so_derivation_takes_over_again() {
    let after = apply_status_request(Some(set("on-hold", None)), StatusRequest::ClearToDerived);
    assert_eq!(after, None);
    assert_eq!(
        reconcile_internal_status(after.as_ref(), derived("up-to-date")),
        derived("up-to-date")
    );
}

#[test]
fn clearing_leaves_a_derived_status_alone() {
    let existing = derived("ready-to-merge");
    assert_eq!(
        apply_status_request(Some(existing.clone()), StatusRequest::ClearToDerived),
        Some(existing)
    );
}

#[test]
fn done_and_merged_and_closed_are_finished_but_on_hold_and_blocked_are_not() {
    let finished: Vec<&str> = ExplicitStatus::ALL
        .iter()
        .filter(|s| s.is_finished())
        .map(|s| s.kind())
        .collect();
    assert_eq!(finished, ["done", "merged", "closed"]);
}
