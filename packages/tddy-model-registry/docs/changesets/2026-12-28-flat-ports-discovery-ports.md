# 2026-12-28 — The registry's provider call and name guard go through discovery's api

**Type:** Refactor

- The ACP agent service reaches the provider through the `ChatCompletions` port and its factory,
  injected by the daemon's composition root (the implementation's `OpenAiClientFactory`), instead
  of building the OpenAI client itself — the crate's production edge to `tddy-discovery`'s
  implementation is gone (allowlist row `P211`) and it edges the `:api` alone.
- The name guard and the agent-list rows read `<tddyhome>/agents` through `DirectoryAgentDefs`
  and `DirectoryHarnessProfiles`, the canonical readers the `:api` ships, so the guard and the
  resolver never disagree about what a name means.
- No behaviour change: every suite kept its assertions, including the name-guard tests pinning
  the guard against real YAML files.

Node p14 of `#flat-ports` (#1486).
