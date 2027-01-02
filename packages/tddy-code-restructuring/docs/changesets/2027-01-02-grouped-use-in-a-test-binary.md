# 2027-01-02 — A test binary's grouped `use` is split for the plan author

**Type:** Feature

`move_test_binary_to_crate` re-points a grouped `use` of the crate the test leaves, such as
`use tddy_coder::{RunGit, WorkflowRecipeResolver};`. Each member is resolved to the crate that defines it.
A group one crate defines whole keeps its shape; otherwise each member that leaves gets a `use` of its
own. Before, every such group refused the move and had to be split by hand.

A glob of the origin is still refused, because it does not say which names the test uses.

Closes the backlog entry *`move_test_binary_to_crate` refuses a grouped or glob `use` of the origin*
(`2026-10-09-restructure-test-binary-move-refuses-a-grouped-origin-use`). `test_binary.rs` goes from 967 to
890 lines: finding the crate that defines a path is now `test_binary/defining.rs`.

Reference: [test-binary-moves.md](../test-binary-moves.md).
