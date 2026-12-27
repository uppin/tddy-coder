# 2026-12-27 — CI builds only the libraries that the lint and the tests share

- The first step of `Changed Rust code` builds libraries only: 147 targets instead of 2,336 when everything is
  selected. Each test's program is linked next, while the lint runs.
- End-to-end tests and tests that need something of the host are linted and no longer linked, as they are not run.
- `Rust build` now stands for the libraries. A test or a program that does not compile turns `Rust tests` and
  `Rust lint` red. A link error in a program that no test starts is not seen.
