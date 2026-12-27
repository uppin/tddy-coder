# 2026-12-27 — Two in-process suites are named as integration tests

**Type:** Refactor

`tddy-daemon`'s `relay_e2e_acceptance` is `relay_forwarding_acceptance`, and `tddy-lsp-executor`'s `e2e_test` is
`shared_server_acceptance`. Both call their crate's own API in one process, over in-memory fakes, and start no program
under test, so they are integration tests and not e2e rigs.

A file name with the word `e2e` marks a suite as e2e to the tag rule of [#1446](https://github.com/uppin/tddy-coder/pull/1446),
and CI does not run that tag; neither name has the word. The Bazel acceptance lists, the daemon's test-placement guard
and the open backlog entry on cheap RPC use the same names. No test body changes.
