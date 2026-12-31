# tddy-daemon-livekit-whole-wiring-tests

Tests only (part of `tddy-daemon-livekit`): the session-room suites that run the real worktree
measurement of `tddy-worktree-service` against git repositories, which the LiveKit plugin names only
by the worktree api's `RoomGit` port (class `wiring_tests_only`): a deep module may not depend on
another deep module's implementation, even in its tests, while a tests-only wiring part may.
