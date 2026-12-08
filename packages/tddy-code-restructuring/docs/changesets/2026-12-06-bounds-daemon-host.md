# 2026-12-06 — the module-file walk resolves a `#[path]` attribute as rustc does

**Type:** Bug Fix
**Streak:** `#bounds` n15 of 15 · PR #1174 · base `master` (standalone)

`tddy-tools restructure move_item` refused every move in a crate holding one `#[path]`-placed
module (`plan is malformed: `mod tests;` leads to neither `tests.rs` nor `tests/mod.rs` …`): the
crate-wide file walk resolved each `mod x;` from the module directory alone. The scanner now reads
a `#[path = "…"]` attribute attached to a `mod` declaration into the child module it scans, and the
walk resolves such a child against the declaring file's own directory (for an inline module,
against the directory the inline module would be a `mod.rs` of) — rustc's rule. The value is read
from the raw text between the masked tokens' `=` and `]`, so comments and literals stay invisible
to the walk.

Reproduced red on master by the new `tests/move_item_path_attribute_acceptance.rs` (three tests:
a static check and an apply in a crate holding a placed test module elsewhere, and an apply out of
a file placing its own tests — `agent_tool_sockets.rs`'s shape), green with the fix, plus two unit
tests on the walk. The static-check acceptance test's expectation states the deep-check note an
item-anchored plan always earns from a plain `check` (the shape `static_check_item_anchors` pins);
the carried-child parity fixture moved its attribute-placed file to where rustc resolves it,
keeping a same-named decoy to pin that the attribute wins. The reparent survey's own `#[path]`
refusal is unchanged — refusing a reparent of an attribute-placed module is by design. The
`docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr` record is deleted by the fixing
commit.
