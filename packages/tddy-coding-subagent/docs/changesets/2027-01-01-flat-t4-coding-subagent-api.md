# 2027-01-01 — An interface and a headless-files module (#1670, `#flat-t4` 67)

`api/` takes the launcher port, the catalog, transports and confinement, and declares
`ApprovalRouting`, `PermissionParking`, `CodingAgentConversation` and `CodingAgentSessions`.
`headless-files/` takes the directory of a headless conversation, and implements
the `HeadlessConversationFiles` port of `api/`. The crate adds
`DrivenCodingAgentSessions` and no longer depends on `tddy-fs-contract`.
