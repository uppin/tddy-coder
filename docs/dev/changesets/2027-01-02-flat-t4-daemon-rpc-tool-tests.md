# 2027-01-02 — the tests of the RPC handlers that run real tools have a part of their own (#flat-t4 85c1)

21 suites of `tddy-daemon-rpc` (119 tests) that run real exec tools are in the tests-only part
`packages/tddy-daemon-rpc/whole/tool-tests`, unchanged in what they assert. `test_util` and `tests/support`
no longer install the tool engine: a suite that needs it passes it in (`test_service_with_tools`,
`with_session_tools`, or the `real-tools` feature for the support's hosts). No production line changes.

No allowlist row is cut. This prepares #1743, which cuts P151: the guard counts the edges of tests too.

## Decisions

- Hand move (operator, 2027-01-02): the 21 suites and `tests/host_git` were moved with `git mv`. The 49 files
  outside `tests/` that build their own test daemon were edited by hand to pass the engine.
- 21 suites, not the 23 that #1743's plan names: #1739 moves `project_home_start_target` and `start_options`
  to `whole/worktree-tests`.
- A new part: `whole/wiring-tests` is over the size limit, and `whole/worktree-tests` would go over it.
- The engine leaves the fixtures here, so #1743 does not have to edit those 49 files.
- A Cargo feature, `real-tools`, for the shared fixtures, so the suites that use their builders change nothing.
- `tddy-daemon-rpc` keeps its `test_bins` and ripgrep: which of the staying suites start those binaries
  cannot be read from their sources, and they add no dependency edge.
