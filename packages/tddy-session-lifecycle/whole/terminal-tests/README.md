# tddy-session-lifecycle-whole-terminal-tests

The terminal and tab suites of `tddy-session-lifecycle`: they drive the real `tddy-terminal-rpc` service over the real host, which
the lifecycle crate may not name. Fixtures stay in `../../tests` and are named with `#[path]`.

Tests only: no library, no binary.
