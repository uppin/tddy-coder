# 2027-01-02 — Opening an item's pull request through the queue

**Type:** Feature

**Packages:** `tddy-work-queue` (+ `api`), `tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-github`, `tddy-agent-launch`,
`tddy-tools` (admission test)

- `tddy-work-queue`: `item_ops::open_pr::open_item_pr` resolves the base (named, else the line parent's branch,
  else the trunk), refuses an unknown item, an item with a PR and an item with no branch **before** GitHub is
  called, opens the PR (draft unless told otherwise) and assigns it through `item_links::assign_pr`; a failure
  after the PR exists says the PR is open. `OpenPrInput` lives in the api; `QueueItems::open_item_pr` is the engine
  method the daemon calls.
- `tddy-github`: `GithubPrApi::create_draft_pr` (default refuses); `RealGithubPrApi` posts `"draft": true`
  (`create_pr_payload`).
- `tddy-tool-engine`: the owner tool `work_item_open_pr` (`work_item_open_pr_tools`), its op and arguments
  (`draft` defaults to true), in the catalogue after the group tools.
- `tddy-daemon-rpc`: the handler `work_queue_tools/open_pr_ops.rs` (project account, repository and trunk resolved
  by the daemon), the vault gate, the PR-watch sync after an open, and the recording client forwarding
  `create_draft_pr`; a wiring test opens a draft through the tool.
- `tddy-agent-launch`, agent commands: the orchestrator prompt, `plan-streak` and `green-yolo` open a PR through
  the queue when the session owns it.
- Flat-deps rows P126/P128/P151 had not landed; the handler is routed through today's files and reaches the queue op
  through the engine port, adding no dependency edge.
- Verified on CI only (the host was under the disk floor for a local build).
