# `session_list_feed.rs` is over the 500-production-line budget

**Detected:** 2026-12-06, `/pr-wrap` step 3.5 of `fix/watch-sessions-never-stalls`.
**Status:** Open

`packages/tddy-agent-launch/src/session_list_feed.rs` holds the shared per-user session feed:
the registry-facing surface (`SessionListFeed`, its lifecycle, the watcher stream) plus the
feed's own `#[cfg(test)]` races module. Measured the way the budget measures (production lines,
to the first `#[cfg(test)]`):

| When | Production lines |
|------|------------------|
| Before `fix/watch-sessions-never-stalls` | 302 |
| After | 521 |

The growth is the quiet-stream reliability work: the watcher stream now carries errors (a
`Broken` phase and two wait helpers that wake on a listing, a breakage, or readiness), the
attach/release lifecycle became two atomic sections, and the in-module race tests grew with
them.

**Why not split here:** the operator set the rule for this branch directly — *"No restructuring
or file splits: record deferrals instead"* — and a split of the feed's stream machinery is
exactly the kind of rename-heavy change the rule suspends. The natural seam, when the split is
taken, is the watcher stream (`WatchState`, `watch_step`, `wait_for_a_listing`,
`wait_for_an_event_or_a_break`, `snapshot_and_drain`, `drain`) into its own module beside the
feed's registry and lifecycle half.

## What would close it

`session_list_feed.rs` under 500 production lines, with the watcher-stream half moved to its
own module (engine-driven per `code-restructuring`, or a mechanical move), and the green
baseline preserved (`./test -p tddy-agent-launch`).
