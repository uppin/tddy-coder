# tddy-host-service-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-host-service` that need
`tddy-task`'s implementation, so `tddy-host-service` itself carries no edge to it.

- `coder_lifecycle_acceptance.rs` runs `coder start` / `coder stop` as kept tasks of the real
  `TaskRegistry`, through the real `OsLoggedProcesses`, against a stub `coder` script.
