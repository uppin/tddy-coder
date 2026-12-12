# PRD: Target sessions run in tmux by default (web prompt)

**Date**: 2026-12-12
**Streak**: `#target-tmux-default` — n2 of 2
**Branch**: `feature/target-tmux-default/web-prompt` (planned)

## Summary

The New-session form shows what the daemon will do: for a start naming a Coder/SSH target, the agent runs in tmux unless the operator turns it off. When the daemon refuses such a start because the target has no tmux, the operator is prompted — **Start without tmux** (retry once with an explicit opt-out) or **Cancel** (install tmux on the target and start again) — instead of reading a raw refusal.

## Proposed changes

- The form's tmux choice becomes tri-state in the request: unset (default), on, off. The toggle renders on for a target start by default and off otherwise; turning it off sends an explicit `false`; the daemon's placement suppressions (sandbox, sandboxed codebase, split) still withhold the choice as today.
- On the daemon's missing-tmux refusal (`FAILED_PRECONDITION` naming tmux) for a start that did not explicitly opt out, the pane prompts with the target named, offering **Start without tmux** and **Cancel**. Start without tmux retries the same start once with `run_in_tmux = false`. Any other refusal is shown as before, with no prompt.

## Acceptance criteria

- [ ] Starting a target session from the form sends no explicit tmux choice by default, and the toggle shows the agent will run in tmux; turning it off sends `run_in_tmux = false`.
- [ ] Starting a non-target session from the form keeps today's default (no tmux) and toggle behaviour.
- [ ] When the daemon refuses a form start because the target has no tmux, the operator is prompted naming the target, with **Start without tmux** and **Cancel**; choosing Start without tmux retries the identical start with `run_in_tmux = false` and the session starts.
- [ ] Choosing Cancel starts nothing and leaves the form as filled.
- [ ] A start that explicitly opted out, or that fails for any other reason, shows the error as today and never prompts.
