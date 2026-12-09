# 2026-12-09 — `move_cluster_to_crate` refuses a cluster whose members are declared at the crate root

**Category:** Tool defect (`tddy-tools restructure`)
**Source:** the `#key-unlock` agent-key-loader restructure (PR #1187, 2026-12-09)

`move_cluster_to_crate` takes `items` anchors, and an `items` anchor is refused on a crate root:
"`packages/tddy-agent-launch/src/lib.rs` is a crate or module root, not a module — moving one moves
everything it declares, which is a plan of its own". A set of top-level modules (`mod`s declared in
`lib.rs`) therefore cannot cluster-move, although a single `move_module_to_crate` (symbol anchor,
file = the module's own file) moves a top-level module fine.

Consequence: a mutually-referencing set of top-level modules cannot be moved at all in one
operation — the cluster remedy the engine names for cycles is unavailable exactly at the root, and
the ordered-single-move alternative is refused for the cycle it would create. Hit on the
`#key-unlock` restructure (PR #1187); the set there turned out to be non-mutual, so ordered single
moves worked.

Suggestion: accept a `symbol` anchor on the first member (the module's own file) with `also`
carrying the rest, as `move_cluster_to_crate` does for nested modules.

- **Claimed by:** none
