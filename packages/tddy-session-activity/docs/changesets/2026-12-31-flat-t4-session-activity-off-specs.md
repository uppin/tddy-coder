# 2026-12-31 — Coding agents are asked through the `CodingAgents` port

**Type:** Refactor

`#flat-t4` 55b (#1640). The crate names `tddy-coding-agent-specs/api` in place of the specs crate. Every parameter that
took a `CodingAgentRegistry` takes `dyn CodingAgents`, and `ActivityServiceImpl::new` starts with `NoCodingAgents`.
The suites over the real registry live in `whole/wiring-tests`. No behaviour change.
