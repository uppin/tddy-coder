# 2026-12-03 — The `work_group_*` tools ride `ListExecTools`

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`connection_service/svc_list_exec_tools_wiring.rs` includes the five `work_group_*` tools in the
offering an addressed session's `ListExecTools` answers, under the same owner/addressed rule as the
other stack tools: the writes only for the queue's owner, `work_group_status` also as a read.
