# Injecting the git port grew files over the 500-line budget

Found by #1651 (`#flat-t4` 43). Production lines, before -> after:

| File | Lines |
|---|---|
| `tddy-agent-launch/src/cli_session_worktree.rs` | 666 -> 697 |
| `tddy-agent-launch/src/opencode_cli_spawn.rs` | 567 -> 569 |
| `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs` | 590 -> 599 |
| `tddy-daemon-rpc/src/project/coordinate_handlers.rs` | 512 -> 523 |
| `tddy-daemon-rpc/src/work_queue/land.rs` | 506 -> 511 |
| `tddy-daemon/src/runtime/mount_host.rs` | 676 -> 679 |
| `tddy-git/testing/src/repo_git.rs` | new, 658 |
| `tddy-session-lifecycle/src/connection_service/stack_child_spawn_tests.rs` | 582 -> 583 |
| `tddy-session-lifecycle/src/connection_service/svc_host_builders.rs` | 552 -> 567 |
| `tddy-session-lifecycle/src/test_util.rs` | 651 -> 658 |
| `tddy-session-split/src/service_util.rs` | 633 -> 648 |

`repo_git.rs` splits along its three traits.
