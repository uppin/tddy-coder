# 2026-12-03 — A work item group follows its GitHub stack

A grouped registered stack is now followed while the queue has it: the daemon keeps one stack
follower per queue, and upstream membership changes land in the group within a minute and are
announced once. A PR joined upstream is added at its position — its item reused when one holds it,
else adopted as a new item; a PR removed upstream has its member detached, and the item stays in
the queue; the members follow GitHub's order; and a stack GitHub no longer has keeps its members
and forgets its number. Each applied change is published to the queue's owner as a
`GroupStackChanged` activity (never delivered — it is the record) and set as the group's
`stack-sync` badge (`stack #N: +#X −Y`). `work_group_sync_stack { group_id }` applies the same
difference on demand. The GitHub inbox watches each followed stack on its own 60-second cadence,
since GitHub's events feed carries no stack event. (#pr-groups 4/5)
