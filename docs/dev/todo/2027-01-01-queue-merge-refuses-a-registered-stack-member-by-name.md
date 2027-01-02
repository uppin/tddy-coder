# A queue merge of a registered-stack member is refused by GitHub, not by the queue

**Status:** Open
**Recorded:** 2027-01-01, PR #1698 (`#queue-truth` 2/12).

`work_item_merge`, `work_queue_land` and a firing merge schedule merge through GitHub's REST merge, which refuses a
member of a registered `gh stack` (*"part of a stack and must be merged using the asynchronous merge REST API"*).
The failure is reported verbatim (`merge of #N by squash failed: …`), so nothing fails opaquely, but the queue does
not refuse before the call with a reason that names `gh stack merge`, as the #1698 plan intended.

What would close it: before the merge call in `DaemonQueueWorld::merge_with`, read whether the PR is in a registered
stack (`tddy-github/api/stacks.rs`) and refuse it naming `gh stack merge`, with a test in
`work_item_git_tools_acceptance.rs` that the fake GitHub saw no merge call. Not done in #1698: the lookup belongs in
daemon-rpc files that the flat-deps rows P126/P128/P151 are cutting, and the change could not be built locally.
