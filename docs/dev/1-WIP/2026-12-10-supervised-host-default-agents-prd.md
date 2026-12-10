# PRD: A fresh supervised install serves a default agent

**Date**: 2026-12-10
**Type**: Bug fix (install / daemon config)

## Summary

`daemon.yaml.production` ships no `allowed_agents`, so a freshly installed host's daemon serves no agent at all: the web roster is empty and every start is refused as not listed. The install should render a default set (and add it to an existing `daemon.yaml` that has none), so a fresh host can serve an agent before any operator editing.

## Acceptance criteria

- [ ] A fresh install's `daemon.yaml` lists the default agents (`claude`, `claude-acp`, `cursor`, `codex`, `opencode` — the dev set minus `stub` and the bundle-gated `codex-acp`).
- [ ] Reinstalling over a `daemon.yaml` without `allowed_agents` adds the default once; an operator's own list is never touched.
