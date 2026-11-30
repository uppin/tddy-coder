# 2026-11-30 — Orchestrator prompt: work queue first, skills, acknowledged starts

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator/main role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) now says:
the work queue is the source of truth (start sessions from a work item and keep its status/PR/notes
current); read the repo's `.agents/skills/` to learn planning vs execution phases and who owns them;
confirm every start and steer was acknowledged (terminal/activity, e.g. Muse's trust dialog) and
release claimed terminals; ask children to report at a stated interval and on finishing via
`tddy-tools send` (`--host` cross-host), and to check a child proactively when its report is overdue; and to match each session's model to its task (never a low-capability model for planning), taken from context or repo skills, else asked of the operator; and to follow sessions with the non-intrusive wait/notification tools or `tddy-tools monitor` — chain-watching (re-wait at once with a long `timeout_ms`, passing back `stream_id`/`next_ack_seq` or `next_cursor`) while it has live children, with waits held in the background and the turn ended so the operator is never kept waiting — using `wake_when_idle` only when it must be woken and the operator is away. It also records the "invalid reference" workaround for a
branch the target host has not fetched. A "Keep the queue moving" section adds the flywheel (hand the next ready item on at once, never leave capacity idle), priority order with dependencies, and resource health (disk floor, memory, CI/rate limits; higher priority gets resources first; never delete another session's files without consent). Every session's brief opens with a disk check reported over the back channel (which also proves the route; a missing report is investigated), and a finished child's worktree is confirmed cleared (`ListWorktrees` / `GetWorktree`). The prompt-content tests (`project_home_prompt_tests.rs`) are removed: they pinned wording, not behaviour. Feature doc:
[project concept § Role prompt](../../ft/daemon/project-concept.md).
