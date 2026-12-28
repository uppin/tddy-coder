# The in-crate tests of every `:api` part run

`tddy_rust_api` declared a library and no test target, so the `#[cfg(test)]` tests of an interface were compiled and
run by nothing. On master that was 33 tests of `tddy-discovery/api` and 3 of `tddy-credentials/api`. Four references in
the first set had stopped compiling when the code moved to `api/`, and nothing said so.

- `tddy_rust_api` declares `api-unit` for every `:api`, as `tddy_rust_crate` declares `<name>-unit`. `dev_crates` names
  the third-party crates that only the tests use.
- `//tools/flat-dependencies:api_unit_tests_test` reads Bazel's rules and fails when an `:api` library has no `rust_test`
  in its package. It covers every `:api`, also one without tests yet, so a test added later runs at once.
- `tddy-actions/api` no longer declares its own `api-unit`; the target keeps its name and its 16 tests.
- `tddy-discovery/api`: the tests of `yield_condition` name `ResultSummary` and `StopReason` where they are now.
