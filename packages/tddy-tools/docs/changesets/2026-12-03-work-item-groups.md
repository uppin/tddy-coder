# 2026-12-03 — The `work_group_*` tools are admissible

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`exec_tool_admission.rs` admits the five `work_group_*` tools (`work_group_create`,
`work_group_add_member`, `work_group_remove_member`, `work_group_move_member`,
`work_group_status`) beside the other stack tools, so an agent calling one through `tddy-tools`
passes the admission gate; the access rule is the shared one — owner for the writes, addressed read
for `work_group_status`.
