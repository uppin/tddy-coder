# 2026-12-28 — The coder binaries wire the specialized-agent ports

**Type:** Refactor

- `tddy-coder-cli` (and `tddy-demo`, whose run is a coder run) builds the `SpecializedAgentPorts`
  a run reaches its specialized agents through: the canonical `<tddyhome>/agents` def reader
  (`DirectoryAgentDefs`) and the backend factory that builds a def's workflow backend from the
  def's credential and endpoint. Wiring only — the crate holds no port implementation.

Node p14 of `#flat-ports` (#1486).
