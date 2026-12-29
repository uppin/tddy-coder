# tddy-session-lifecycle-whole-jail-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-session-lifecycle` that
start a jailed session. A jail is spawned on the platform sandbox backend, which this part installs
from `tddy-daemon-sandbox-whole`; `tddy-session-lifecycle` carries no edge to a backend.
