# An item's distance from the trunk shows no count

**Status:** Open
**Recorded:** 2027-01-02, PR #1708 (`#queue-truth` 12/12).

`trunk.behind` reads *behind master* for an item whose open PR GitHub reports `mergeable_state == "behind"`. It does not
say by how many commits: the inbox's rows carry no PR base sha, no commit parents and no compare, so no count can be
read from them. The orchestrator chose that over a bigger, locally unverifiable wiring (2027-01-02), and the port keeps
no count field that nothing fills.

What would close it: read the count with `git` in the queue owner's checkout, as `chain_health_reads::behind_of` does
(`count_divergence` between `origin/<trunk>` and `origin/<item branch>`, the clone fetched), fill it in the session-lifecycle
trunk adapter (`svc_trunk_watch_wiring/queue_trunk.rs`), replace `TrunkReading.behind` (a set) with a count per item, and
let `trunk_signals` write `N commits behind master`. The repository root and the fetch belong to the flow site in
`tddy-daemon-rpc` (`commit_flow::flow_site`), so the reading has to be built where that site is available.
