# 2026-12-26 — Thread-safe OS user lookup

**Type:** Bug Fix

Tests that asked who they run as sometimes got another account's name: about 45 test helpers
called `getpwuid`, which answers from static storage every caller in the process shares, so
parallel tests in one binary read the entry while another overwrites it — and the failure surfaced
far from the cause (`user not mapped to OS user`, `user 'system' not found`,
`control characters are not allowed`).

`os_user::this_os_user` is now the one lookup, on `getpwuid_r` into a buffer the call owns: on
`ERANGE` it grows the buffer and asks again; any other failure, and a missing entry, panics naming
the uid. It never answers from `$USER` or any other source. Every helper in the test suites of
`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, `tddy-daemon-kernel`,
`tddy-supervisor` and `tddy-spawn` uses it; the by-name lookups of other accounts (`nobody`,
`daemon`, `games`) became private `getpwnam_r` helpers, which share none of that storage either.
`tddy-daemon-kernel` and `tddy-supervisor` gained the crate as a dev-dependency.
