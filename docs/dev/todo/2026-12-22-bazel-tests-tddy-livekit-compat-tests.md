# 2026-12-22 — Bazel: `tddy-livekit-compat-tests` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 6/10 (`feature/bazel-rust-3/livekit-e2e-compat`, PR #1344) — build tddy-e2e and tddy-livekit-compat-tests

## Why it was deferred

Every suite below starts a LiveKit server container (`LiveKitTestkit::start()`), a host service Bazel's sandbox does not provide, so they stay excluded per operator decision (2026-12-23); the crate's other targets (library, `-unit`, `livekit_test_placement`) run on Bazel (#1344). Cargo still runs every test (`./test -p tddy-livekit-compat-tests`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-livekit-compat-tests/tests/acp_session_livekit.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/broadcast_and_room_metadata.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/coder_publishes_session_metadata_to_participant.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/coder_serves_connection_service_from_participant.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/common_room_duplicate_identity_repro.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/common_room_integration_status.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/common_room_rpc_participant_rejoin_repro.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/common_room_set_metadata_handshake_repro.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/failed_join_signalling.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/forward_to_peer_shared_registry.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/forwarded_rpc_is_stamped_by_the_receiver.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/livekit_integration_status.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/livekit_peer_daemons_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/livekit_terminal_rpc.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/participant_metadata_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/room_connector.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/room_roster_livekit.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/rpc_client_factory.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/rpc_scenarios.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/rpc_three_participant_forward.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/session_room_livekit_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/terminal_service_livekit.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/token_generation_livekit.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/token_service_livekit.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |

`bazel/acceptance/livekit-e2e-compat.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

- **LiveKit Docker container tests** — add per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker / `LIVEKIT_TESTKIT_WS_URL`, or replace container startup with an in-process LiveKit signalling double.
- **Nested seatbelt / host tools (`tmux`, `ssh-keygen`, `ssh-agent`)** — per-test `no-sandbox` tag or hermetic tool fixtures; `/green` verifies each non-Docker file first (Lesson 34) and deletes any row that passes as-is.
