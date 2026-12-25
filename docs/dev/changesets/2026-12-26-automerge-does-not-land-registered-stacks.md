# 2026-12-26 — `#automerge` cannot land a registered-stack PR; a stack lands with `gh stack merge`

**Type:** Chore (workflow docs) · **Packages:** none

Operator request, 2026-12-26: find out empirically how the `#automerge` comment gate behaves on PRs that
are members of a registered `gh stack`.

**Measured** (throwaway PRs on a scratch base branch, never `master`; `gh stack` v0.3.0; details and run
links in [ci.md § Registered stacks](../guides/ci.md#registered-stacks-automerge-does-not-apply)):

- `#automerge` on the middle, the bottom, and the last remaining PR of a stack all failed (😕, nothing
  merged, nothing armed). So did a hand-run `gh pr merge --squash` and `--squash --auto`. GitHub:
  *"This pull request is part of a stack and must be merged using the asynchronous merge REST API."*
- `gh stack merge <N> --yes --squash` landed the PRs: bottom-up, atomically up to `<N>`, one squash commit
  per PR; GitHub retargeted the next PR to the base and rewrote its head, so no repoint was needed.
- Not exercised: `--auto` against a *blocked* stack PR on `master` (needs required checks on the base).

**Docs corrected** so each states the observed rule — `#automerge` for a standalone PR based on `master`,
`gh stack merge` (the orchestrator's) for a registered stack, no repoint after `gh stack merge`:
`docs/dev/guides/ci.md` (new section), and in `.agents/`: `skills/pr-stack`, `skills/behaviour-modifiers`,
`commands/squash-pr`, `green-yolo`, `fix-pr`, `merge-pr-stack`, `yolo-streak`, `plan-streak`.

**Not changed:** `.github/workflows/automerge.yml` still calls `gh pr merge`, so it still fails on a stack
member; making it call the asynchronous merge REST endpoint for stack members would be a separate code
change.
