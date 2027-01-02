# 2027-01-02 — a coder run is handed its terminal service and its workflow recipes

**Type:** Refactor (#1726, `#flat-t4` 54d and 54f)

- `tddy-coder` names neither `tddy-terminal-rpc` nor `tddy-workflow-recipes`, its tests included, only their interfaces.
  Allowlist rows P82 and P85 are cut.
- The binary builds `terminal_session.TerminalSessionService` behind `RpcSurfaces::terminals`
  (`tddy_coder_cli::session_terminals`). The coder keeps its roster and the refusal texts.
- `RunGit` carries `recipes: Arc<dyn WorkflowRecipes>` and `reports: Arc<dyn GoalReports>` in place of the worktree
  factory. `GoalReports` is new in `tddy-workflow-recipes/api`; `tddy_coder_cli::wire_git` builds a `RunGit`.
- `build_remote_allowlist` is `tddy_coder::remote`'s. `tddy_coder::resolve_workflow_recipe_from_cli_name` is gone.
- Suites that run the real recipes or the real terminal service live in `tddy-coder-cli` and in the recipes' wiring tests.
- No RPC, message, file, flag or text changes.

A new terminal kind needs an arm in `ServedRoster::start`, and an `AskedTerminal` variant if the coder words its
refusal differently.
