# 2026-12-24 — The 49 tests whose subject is real git itself

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 16/19 (`feature/bazel-rust-2/git-stub-merge`, PR #1325) — closing the last `host_git_until` markers

## What is left

49 tests still carry `host_git_until("git-stub-merge")`. They are not stub gaps: each tests a behaviour `tddy-git-stub` refuses by design (it runs no programs and speaks no network transport), so moving them onto the stub would delete what they test. The operator rule is that no test depends on the host git, so they wait for a reshape-or-remove decision (reported to the orchestrator 2026-12-24):

| Group | Tests | Files | The git behaviour they need |
|---|---|---|---|
| Hooks | 12 | `tddy-daemon-rpc/tests/async_start_acceptance.rs` (5), `tddy-daemon-rpc/tests/project_home_git_tools_acceptance.rs` (1), `tddy-session-lifecycle/tests/session_list_starts_acceptance.rs` (5), `tddy-session-lifecycle/tests/session_start_deadline_acceptance.rs` (1) | `worktree add` executing `.git/hooks/post-checkout` (hold/release and refusing-hook fixtures) |
| SSH transport | 22 | `tddy-agent-launch/tests/agent_git_ssh_acceptance.rs` (5), `clone_askpass_acceptance.rs` (8), `local_own_session_ssh_key.rs` (1); `tddy-daemon/tests/session_agent_remote_acceptance.rs` (1); `tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` (1), `session_sync_livekit_acceptance.rs` (6) | `clone`/`fetch` (and session-sync push) over `ssh://`/`host:path` against a real sshd, with askpass |
| Pack serving | 13 | `tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` (12), `remote_git_ssh_serve_acceptance.rs` (1) | The daemon serving `upload-pack`/`receive-pack` to a real git client |
| HTTPS | 2 | `tddy-session-lifecycle/tests/session_start_deadline_acceptance.rs` (2 of its 3) | `clone` over `https://` (a never-finishing clone for the deadline tests) |

## What would close it

A decision per group: reshape the fixture so the subject is testable without real git (a stub-side hold instead of a hook, a local-path remote instead of ssh), or remove the test and say where its coverage went. With the last group settled, delete `host_git_until` from `tddy-workspace-bins` (and the re-export in `tddy-testing-commons`), and the strict guard (`tddy-testing-commons/tests/host_git_marker_guard.rs`) passes with no exemption table.
