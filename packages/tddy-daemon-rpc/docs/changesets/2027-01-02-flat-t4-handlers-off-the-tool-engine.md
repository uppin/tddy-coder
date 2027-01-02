# 2027-01-02 — The handlers are given the tool engine through ports

**Type:** Refactor

The crate no longer depends on `tddy-tool-engine` (`#flat-t4` 85c). It runs a main's tools through the ports of
`SessionTools`, and holds the `ExecToolService` adapter. See [architecture.md](../architecture.md).
