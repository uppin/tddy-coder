# `answers_a_grpc_client_at_the_coordinate_it_serves` failed once with a connection reset

**Found:** 2026-12-26, on a Bazel run of `//packages/tddy-index-daemon:test-dual_transport_acceptance` while wrapping
`#1378`. Seen once; the next 20 runs of the target passed (`--runs_per_test=20`), so it is not root-caused.

The call failed with `transport error ... ConnectionReset` after the TCP probe had connected. The test takes a port by
binding and releasing it (`a_free_port`) while sibling tests of the same binary do the same and kill their servers, so
two tests landing on one port is the likely race; this is unproven.

**What would close it:** have the daemon bind port 0 and report the port it got, so no test picks one.
