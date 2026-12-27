# 2026-12-27 — Script, install-config and VM suites have packages of their own

**Type:** Refactor

The suites that read or run the root scripts live in `packages/tddy-e2e/scripts` (`tddy-e2e-scripts`), which depends on no
crate of this repository. `install_supervisor` lives in `packages/tddy-e2e/install-config`, with `tddy-supervisor` and
`tddy-daemon-kernel`, and the three guest-booting suites in `packages/tddy-e2e/vm`, with `tddy-vm-testkit`. Before, every
one of them linked all of `tddy-e2e`'s dependencies.

It is a move: test names and bodies are unchanged, and there are 181 tests before and after. 172 pass; the 9 that boot a
guest are `#[ignore]`d and were only built.

Rebuilding `install_script` after a public change in `tddy-core` took 65 s and 35 build actions, and now takes under 2 s
and compiles nothing (two runs each, on a 16-core host other builds were using too).

`tddy-e2e` no longer declares dependencies that nothing in it uses.
CI runs the script and install-config suites: the `e2e` tag covers only the suites left in `packages/tddy-e2e`.
Where a suite belongs: [testing.md](../guides/testing.md#where-a-suite-lives-decides-what-it-links).
