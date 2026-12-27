# tddy-e2e-vm

Flat-dependency class: `wiring_tests_only` (`testonly`). The production tests that boot a real QEMU guest through
`tddy-vm-testkit` and check `tddy-daemon`, `tddy-supervisor` and the sandbox runner inside it. Every one is `#[ignore]`d;
`./vm-tests` runs them.
