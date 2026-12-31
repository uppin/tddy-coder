use super::*;

// -----------------------------------------------------------------------
// effective_base_ref unit tests
// -----------------------------------------------------------------------

fn node_view_with_pr(
    node_id: &str,
    parents: &[&str],
    phase: ChildPhase,
    pr: PrLiveStatus,
) -> NodeView {
    NodeView {
        node_id: node_id.to_string(),
        branch: format!("feature/{node_id}"),
        parent_dep_ids: parents.iter().map(|s| s.to_string()).collect(),
        child_session_id: None,
        child_state: None,
        child_phase: phase,
        pr,
    }
}

/// `effective_base_ref_skips_merged_ancestor_returns_default_branch` — when the only
/// parent node's PR is merged, `effective_base_ref` must skip it and return `default_branch`.
#[test]
fn effective_base_ref_skips_merged_ancestor_returns_default_branch() {
    // n1 (root) → merged PR
    // n2 depends on n1 (which is merged) → effective base should collapse to default_branch
    let views = vec![
        node_view_with_pr("n1", &[], ChildPhase::PrOpen, PrLiveStatus::Merged),
        node_view_with_pr(
            "n2",
            &["n1"],
            ChildPhase::PrOpen,
            PrLiveStatus::Open {
                number: 2,
                base: "feature/n1".into(),
            },
        ),
    ];

    let base = effective_base_ref("n2", &views, "master");

    assert_eq!(
        base, "master",
        "effective base of n2 must be 'master' when its only parent (n1) is already merged"
    );
}

/// `effective_base_ref_returns_nearest_unmerged_ancestor_branch` — when a middle ancestor is
/// not yet merged, `effective_base_ref` must return that ancestor's branch.
#[test]
fn effective_base_ref_returns_nearest_unmerged_ancestor_branch() {
    // Linear: n1 (merged) → n2 (open PR, base=master after n1 merge) → n3 (open, base=feature/n2)
    // n2 is still open, so n3's effective base is feature/n2
    let views = vec![
        node_view_with_pr("n1", &[], ChildPhase::PrOpen, PrLiveStatus::Merged),
        node_view_with_pr(
            "n2",
            &["n1"],
            ChildPhase::PrOpen,
            PrLiveStatus::Open {
                number: 2,
                base: "master".into(),
            },
        ),
        node_view_with_pr(
            "n3",
            &["n2"],
            ChildPhase::PrOpen,
            PrLiveStatus::Open {
                number: 3,
                base: "feature/n2".into(),
            },
        ),
    ];

    let base = effective_base_ref("n3", &views, "master");

    assert_eq!(
        base, "feature/n2",
        "effective base of n3 must be feature/n2 (its unmerged parent branch), not 'master'"
    );
}

/// `effective_base_ref_root_node_returns_default_branch` — a root node with no parents
/// must always return `default_branch` as its effective base.
#[test]
fn effective_base_ref_root_node_returns_default_branch() {
    let views = vec![node_view_with_pr(
        "n1",
        &[],
        ChildPhase::NotSpawned,
        PrLiveStatus::None,
    )];

    let base = effective_base_ref("n1", &views, "master");

    assert_eq!(
        base, "master",
        "root node with no parents must use default_branch as effective base"
    );
}
