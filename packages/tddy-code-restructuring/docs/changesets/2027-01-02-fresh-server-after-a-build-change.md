# 2027-01-02 — An operation that changed what is built is followed by a fresh rust-analyzer

**Type:** Fix

In a Bazel workspace, the operation after one that changed what is built goes on with a new server started
with the new description, and the old one has ended before it starts. The old server used to be given the
description and kept everything it had analysed before, so its memory grew with every such operation.

Reference: [bazel-workspaces.md](../bazel-workspaces.md#what-rust-analyzer-is-told-bazelproject).
