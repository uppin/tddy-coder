# 2026-12-09 — A frozen agent's capture cannot be read on the web

**Category:** Future enhancement
**Source:** `docs/dev/1-WIP/2026-12-09-hard-stop-freeze-capture.md` (`#hard-stop` 2/5, PR
[#1192](https://github.com/uppin/tddy-coder/pull/1192)). The operator deferred this on 2026-12-09.

When a termination task's grace runs out, it captures the agent before the SIGKILL, into
`<session dir>/artifacts/freeze-captures/<UTC time>-<trigger>/`: `sample.txt`, `footprint.txt`,
`vmmap.txt` or `proc.txt`, `ps.txt`, and `summary.json`. Four things name the directory:

- the task log;
- the daemon log;
- `SignalSessionResponse.capture_path`;
- an AttentionRequired `AgentCaptured` notification.

Reading a capture still means opening the files on the host.

**Why deferred.** Nothing on the web surfaces arbitrary session artifacts today. `ListSessionWorkflowFiles` and `ReadSessionWorkflowFile` serve an allowlist (`session_workflow_files.rs`), and the context docs show only manifest artifacts. A capture viewer needs that allowlist to grow a directory listing, or needs a viewer of its own. Getting the capture taken at all was the 2026-12-06 incident's gap, and it is not blocked on this.

**What remains.**
- Serve a session's `artifacts/freeze-captures/*` read-only: list, read, size-bounded.
- Link the `AgentCaptured` notification to it from the drawer.
- Render `summary.json` as the index, showing each tool's status.
