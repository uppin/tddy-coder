# 2026-11-29 — A close removes only a worktree the daemon cut for the session; every home session owns its worktree

**Type:** Bug Fix · **Packages:** `tddy-session-lifecycle`, `tddy-session-activity`,
`tddy-daemon-kernel`, `tddy-worktree-service`, `tddy-agent-launch`, `tddy-tool-engine`,
`tddy-daemon-rpc` · **Base:** `master`

Problem: closing a session force-removed a worktree the daemon did not create. On 2026-11-28
17:31, `CloseSession` of claude-cli session `01a222b8` — started with a client-supplied
`repo_path` equal to orchestrator `01a20f10`'s home worktree; its start log said "not
daemon-managed; not removed on session end" — deleted that home via
`svc_close_session.rs remove_local_worktree → tddy_worktree_service
force_remove_worktree_under_repo`.

Root cause: the close planned a session's own worktree for removal on a **path-shape** check
(`is_daemon_managed_worktree`: the path contains a `.worktrees` component). A client-supplied
`repo_path` that happens to sit under `.worktrees` — an orchestrator's or project-home's worktree —
passes it, although the daemon cut no worktree for that session. The shared project home is what
made one session's close able to destroy every other session's checkout: main and every
orchestrator of a project ran on the same `<worktrees root>/<project_id>/home`.

## Responsibility

- A close (and a delete's worktree removal) removes a worktree only when the session's changeset
  records it as the worktree the daemon cut **for that session**
  (`tddy_session_activity::session_deletion::records_its_own_worktree`). A client-supplied
  `repo_path` — an arbitrary checkout, or another session's or a project's home worktree — records
  none, so nothing is removed. A changeset that cannot be read records nothing either.
- A close never removes a worktree another session this daemon holds a live agent for records as
  its checkout (`LiveSessions::ids`), whatever its own record says.
- Every project-home (`project-home` role) and orchestrator session is placed in its **own** home
  worktree: detached at the project's trunk ref, at
  `<worktrees root>/<project_id>/homes/<session_id>`, cut by the same provisioning that cuts every
  other session's worktree (`provision_cli_worktree`, keyed on the standing role), recorded in the
  changeset like every other cut.
- `RefreshHome` keeps working on the caller's own home worktree — now genuinely per session:
  refreshing one orchestrator's home no longer moves another's.
- A home worktree is removed when its own session is deleted (`DeleteSession`), through the
  git-aware removal the delete already runs for session-owned worktrees.
- A home/orchestrator session placed before per-session homes (its records name the shared
  `<project_id>/home`) migrates to its own worktree when it is resumed: the worktree is ensured at
  the trunk, its changeset and `.session.yaml` are rewritten to name it, and it resumes there.
- `DeleteWorktree` refuses every home worktree of the project — the legacy shared one and every
  per-session one — not only the shared path.

## Boundaries

- Does **not** remove the legacy shared home worktree of a project, and does not migrate a
  **running** legacy session — only a resumed one. A shared home left behind by an upgrade is
  cleaned up by an operator (`git worktree remove`), tracked in `docs/dev/todo/`.
- Does **not** add the live-session guard to the delete path's worktree removal (it is sync, and
  the live set is the daemon's async snapshot) — tracked in `docs/dev/todo/`.
- Does **not** change target (ssh/Coder) worktree removal, split codebase halves, agent clones, or
  the web UI.
- Does **not** change which sessions are offered the project-home tools, nor the read-only tool
  catalogs — the reach already resolves through the session's recorded worktree, which now names
  the per-session path.

## Dependencies

None — this lands on its own. It reuses `home_worktree.rs`'s detached-at-trunk mechanics
(`fetch`/`resolve`/`worktree add --detach`, fast-forward-only refresh) for the per-session path.

## Verification

- Red, against the old code: `tddy-session-lifecycle tests/close_session.rs` — closing a session
  started with another session's worktree as its `repo_path` removed that worktree
  (`Remove … "removed"`), and closing the session that created a worktree removed it while another
  live session worked in it; the placement, migration, refresh and delete tests failed the same
  way (four in `tddy-session-lifecycle`, two in `tddy-daemon-rpc`).
- Green, after: all of the above keep the worktree; a daemon-cut session's close still removes its
  own worktree once nothing else works in it. One scoped run, 15 targets, 0 failures:
  `tddy-agent-launch` lib 456, `tddy-daemon-kernel` lib 162, `tddy-daemon-rpc` lib 83 +
  base-freshness 3 + orchestrator exec tools 9 + worktree tools 10, `tddy-session-activity` lib
  110, `tddy-session-lifecycle` lib 191 + close_session 65 + ensure-project-home 30 +
  orchestrator sessions 10, `tddy-tool-engine` lib 79 + lifecycle tools 25,
  `tddy-worktree-service` lib 34 + base freshness 4. Clippy `-D warnings` clean over all seven
  packages.
- Three CI-found follow-ups, closed in the same PR: the Telegram delete fixture now writes the
  changeset a delete's worktree removal acts on; the replace-edge test whose premise was the
  shared home (a diverged home refusing a replace) is replaced by the per-session guarantee — a
  replace succeeds beside an outgoing main whose own worktree holds a commit, and that worktree is
  left standing; the `DeleteWorktree` guard canonicalizes through the `Fs` port, not `std::fs`
  (`fs_port` green locally; the Telegram and replace-edge suites and the all-targets lint are
  CI's to confirm — this host's disk could not hold another full local cycle).
