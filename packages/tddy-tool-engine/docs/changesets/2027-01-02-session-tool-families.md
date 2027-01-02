# 2027-01-02 — the session tool families are a library part (#flat-t4 85b)

The work queue, work item, work group, app debug, base freshness, host, path access, session file, session
message and task tool modules are in `session-tools` (`tddy_tool_engine_session_tools`); `ToolDef` and
`ToolOutcome` are in `contract` (`tddy_tool_engine_contract`). No re-export. `work_queue_caller_from_records`
and `with_work_and_group_session_tools_offered_to` take a `SessionRecordReader`.
