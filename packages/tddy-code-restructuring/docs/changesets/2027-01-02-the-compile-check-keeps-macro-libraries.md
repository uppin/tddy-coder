# 2027-01-02 — The compile check keeps the macro libraries

**Type:** Fix

In a Bazel workspace the compile check leaves every output on disk. Before, the check an apply runs first
could delete macro libraries rust-analyzer was about to load: Bazel found them in its cache and did not
download them. The apply then ended with "the index is ready and rust-analyzer still gives no hover".

Reference: [bazel-workspaces.md](../bazel-workspaces.md).
