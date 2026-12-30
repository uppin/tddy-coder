# Two split-session suites over linked agent files fail on `master`

**Status:** Open
**Recorded:** 2026-12-30, while verifying PR #1605 (`#flat-t4` 37)

In `packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs` (a `livekit` target),
two tests fail on `master` as well as on the branch, 13 others pass:

- `a_split_sessions_context_dir_recreates_the_repos_claude_skills_link`
- `a_split_sessions_linked_claude_md_still_leads_with_the_managed_codebase_preamble`

Both starts are refused: the batch serves `.agents/skills/tdd/SKILL.md`, and its manifest advertised
the hash of an empty file for it (`e3b0c442…`).

Reproduce with a running LiveKit server:

```
scripts/bazel-livekit.sh //packages/tddy-daemon:nonhermetic-test-remote_managed_worktree_cross_host_acceptance
```
