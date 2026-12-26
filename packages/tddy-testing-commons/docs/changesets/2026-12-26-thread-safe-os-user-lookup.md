# 2026-12-26 — Thread-safe OS user lookup

**Type:** Bug Fix

Tests that asked who they run as sometimes got another account's name: about 45 test helpers
called `getpwuid`, which answers from static storage every caller in the process shares, so
parallel tests in one binary read the entry while another overwrites it — and the failure surfaced
far from the cause (`user not mapped to OS user`, `user 'system' not found`,
`control characters are not allowed`).

`os_user::this_os_user` is now the one lookup, on `getpwuid_r` into a buffer the call owns: on
`ERANGE` it grows the buffer and asks again; any other failure, and a missing entry, panics naming
the uid. It never answers from `$USER` or any other source. `OsUser` carries the account's `uid`
and `gid` too, and `os_user::os_user_named` reads the entry of an account by name (`getpwnam_r`),
panicking with the account's name when there is none — both over one private lookup that owns the
buffer, the `ERANGE` loop and the reading of the entry while the buffer is alive. Every helper in
the test suites of `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`,
`tddy-daemon-kernel`, `tddy-supervisor` and `tddy-spawn` uses one of the two; `tddy-daemon-kernel`
and `tddy-supervisor` gained the crate as a dev-dependency.
