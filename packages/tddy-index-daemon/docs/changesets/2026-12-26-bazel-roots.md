# 2026-12-26 — The code index serves a Bazel workspace

**Type:** Feature

A root with a `MODULE.bazel` that depends on rules_rust is a Rust workspace. A change to a file its build
is described in replaces the root's rust-analyzer on the next request, unless an operation has the root's
turn. A navigation or symbol request whose server is replaced fails as unavailable, saying so, at once.
A tree the build system cannot check is `FailedPrecondition`.

Reference: [code-index-service.md](../code-index-service.md).
