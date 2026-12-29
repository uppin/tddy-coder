# 2026-12-29 — Muse sessions refuse to start: `--hooks` is not a muse flag

**Type:** Fix
**Packages:** `tddy-coding-agent-specs`, `tddy-session-lifecycle`

## Problem

Creating a new Muse (`muse-cli`) session failed at once with
`invalid TUI options: error: unexpected argument '--hooks' found`. Since #1361,
`muse.yaml` prefixed every muse launch — start and resume — with
`--hooks .agents/permissions/muse-hooks.json`, and resumed with `--continue`.
The installed muse (1.5.5) accepts neither: `--hooks` exists on no subcommand
(probed on the TUI and `muse exec`), and resume is the `resume` subcommand.

## Fix

- `muse.yaml` renders `[--model M] [PROMPT]` on a start and `resume --last` on a
  resume; root options (the spliced `-c hooks=…`) may sit on either side of
  `resume`, so the slots splice stays valid.
- The repo-bound permission policy still reaches every managed muse launch:
  `slots::render` merges `.agents/permissions/muse-hooks.json` (when the
  worktree carries it) into the one `-c hooks=…` entry the `muse-config-arg`
  adapter renders, beside the daemon's own hooks. A second `-c hooks=` is
  refused by muse as a clashing key, so the merge is the only ride; a malformed
  manifest refuses the launch rather than silently dropping the policy.
- `.agents/permissions/README.md` records that the December `--hooks`
  verification no longer reproduces on 1.5.5 and how the policy is picked up now.

## Decisions

- Merge the repo policy into the daemon's `-c hooks=` value instead of
  dropping it with the flag: the alternative (a static `-c hooks=` in
  `muse.yaml`) clashes with the adapter's entry on every managed launch, and
  dropping the policy outright would silently lose the #1360/#1361 deny tiers.
- `resume --last` replaces `--continue`: it is muse's own spelling of "resume
  the most recent session in this workspace", which is what a per-session
  worktree launch means.
