# 2026-12-03 — A work item group owns one session over all its PRs

A group can now start **one session of its own** whose scope is all of its PRs — a sweep, a cascade
rebase, a fixer. `work_group_spawn_session` (the queue owner's) starts it on the first unmerged
member's branch, `work_on_selected_branch`, so it adopts that member's existing worktree; the
initial prompt is the group brief (title and description, a member table with each member's PR,
branch, base and phase, and the two tools), and the group's files ride in as start files. It is
refused, naming the reason, for a group with no member left to start on, a live group session, and
a first member whose worktree a live member session holds. The session is recorded on the group
item, and it alone is offered `work_group_member_worktree` — a worktree on any member's branch,
reusing one actually checked out on that branch or creating one, refused for a live holder and
under the 25 GiB free-disk floor, never offered by queue access (the owner included). The queue
view's group row carries **Start group session** — disabled with the reason when a session cannot
start — and shows the live group session as a chip that opens it. (#pr-groups 5/5)
