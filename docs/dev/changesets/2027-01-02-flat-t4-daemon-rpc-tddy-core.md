# 2027-01-02 — the daemon's RPC handlers off `tddy-core` (#flat-t4 84b)

`tddy-daemon-rpc` names each former `tddy-core` item in the library or interface that owns it, and no longer depends on `tddy-core` (row P128 cut). Three suites
write their session record with `write_initial_tool_session_metadata_on` instead of the `tddy_core::testing` builder. No behaviour change.
