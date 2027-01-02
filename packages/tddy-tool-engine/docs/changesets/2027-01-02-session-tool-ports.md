# 2027-01-02 — ports for a session's exec tools, and the call log as a library (#flat-t4 79)

`tddy-tool-engine/api` gains `ShellExecTools`, `OfferedTools`, `SessionTools` and `SessionToolRole` (moved from
the engine, no re-export). The engine implements them (`EngineExecTools`, `EngineOfferedTools`,
`session_tools()`). `tool_call_log` is the library part `tddy-tool-engine/call-log`.
