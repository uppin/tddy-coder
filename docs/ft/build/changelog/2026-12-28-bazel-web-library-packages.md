# 2026-12-28 — Every web package type-checks and runs its unit tests with Bazel

All 18 web packages build, type-check and run their unit tests with Bazel. What a package ships depends only on the
type declarations of the others; Bazel refuses anything else, and a guard reads the whole graph. The check `Web lint` is
back and covers the code of every web package, `tddy-web` included. The specs of five packages are not type-clean yet.

The bundles and the Cypress specs are not on Bazel yet.

See [build/bazel.md](../bazel.md).
