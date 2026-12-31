# tddy-session-lifecycle-whole-jail-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-session-lifecycle` that
start a jailed session. A jail is spawned on the platform sandbox backend, which this part installs
from `tddy-daemon-sandbox-whole`; `tddy-session-lifecycle` carries no edge to a backend.

A jail is reached through the runner's host relay. `tddy-session-lifecycle` does not install it (the
daemon does, at startup), so each suite installs `tddy_sandbox_runner::RunnerHostRelay` with
`tddy_daemon_sandbox::install_host_relay` beside the backend. Without it a jailed start fails with
`NoHostRelay`.
