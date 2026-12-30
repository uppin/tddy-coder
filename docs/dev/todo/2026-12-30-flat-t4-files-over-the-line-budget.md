# Two files of #flat-t4 18 are over the 500-production-line budget

**Added:** 2026-12-30, by `/pr-wrap` on PR #1583.

- `packages/tddy-agent-backend/api/adapters.rs`: 577 lines (a new file). The seam is the headless
  renderer port and its protocol values (from `HeadlessMcpServer` to the end), which make a module of
  their own beside the stream and launch adapter ports.
- `packages/tddy-session-agents/src/coding_agent.rs`: 476 -> 514 lines. The seam is session starting
  (`start_headless_session`, `start_acp_session`), separate from the roster's attach and resolution.

Both are module moves with no behaviour change, for the restructure engine
(`code-restructuring` skill). Deferred from #1583 so that the dependency cut lands without a second
rewrite of the moved code.
