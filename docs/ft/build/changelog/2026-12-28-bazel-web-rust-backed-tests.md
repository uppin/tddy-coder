# 2026-12-28 — The web tests that start Rust programs run on both sides' changes

The LiveKit transport specs and the TypeScript test of the protobuf contract run again, as Bazel tests with the Rust
programs they start as inputs. A pull request that changes a program or the web code runs them, in the check
**`Web tests with Rust programs`**.

See [build/bazel.md](../bazel.md).
