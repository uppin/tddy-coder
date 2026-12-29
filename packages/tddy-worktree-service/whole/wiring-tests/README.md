# tddy-worktree-service-whole-wiring-tests

Tests only (part of `tddy-worktree-service`): the suites that drive the worktree service over the real
remote-shell transports of `tddy-remote-shell`, which the service itself names only by their ports,
and that read a session's PR view through the real GitHub inbox (class `wiring_tests_only`): a deep
module may not depend on another deep module's implementation, even in its tests, while a tests-only
wiring part may.
