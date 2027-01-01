# 2027-01-01 — Coding agents as subagents behind an interface

**Type:** Refactor (#1670, `#flat-t4` 67)

- `tddy-coding-subagent/api` holds the launcher port, the values of a launch, what is read from an
  agent's spec, and the ports `ApprovalRouting`, `PermissionParking`, `CodingAgentConversation` and
  `CodingAgentSessions`.
- `tddy-coding-subagent/headless-files` is a deep module with the files of a headless conversation, behind the
  `HeadlessConversationFiles` port of the interface, which `tddy-daemon` injects.
- `tddy-session-agents`, `tddy-session-lifecycle` and `tddy-daemon-rpc` name the interface only.
  `tddy-daemon` installs `ApprovalRoutes` and `DrivenCodingAgentSessions`.
- `DaemonSessionHost::with_coding_agent_launcher` takes the launcher and the sessions together. No
  behaviour changes, and no RPC.
- The suites of `tddy-daemon-rpc` that open a real conversation or use the real approval routes are in
  the new wiring part `whole/coding-agent-tests`; `acp_agents_from_spec_acceptance` is in
  `tddy-session-lifecycle/whole/wiring-tests`.
- Allowlist rows P127, P259 and P285 are cut.
