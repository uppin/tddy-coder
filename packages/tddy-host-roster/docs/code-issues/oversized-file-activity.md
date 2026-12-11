# oversized-file: `packages/tddy-host-roster/src/activity.rs`

**Location:** `packages/tddy-host-roster/src/activity.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` step 3.5 file-length gate
**Metrics:** 608 production lines (to first `#[cfg(test)]`; the file carries no test module) — measured `awk '/#[cfg(.*test/{exit}{n++}END{print n}'` over the whole PR range `origin/feature/host-roster/coder-schedule...HEAD`
**Restructure:** required — split along its three concerns (text shaping `host_event_text` + helpers, the pure `diff_roster_views` + `UnreachableDebounce` state machine, the `HostActivityPublisher` loop) into sibling modules, `/code-restructuring` territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 608 | first detection — the file was created at this size by #1127 (`#host-roster` 8/10) |
| 2026-12-09 | 608 → 609 | #1188 (`#key-unlock` 2/7): one more full-field literal for the new `PendingPassphrase` notification source. Not split: the same rollout pattern reaches this file in the stack's later nodes, so a split now would conflict with each of them — deferred to a follow-up after the stack lands |
| 2026-12-11 | 609 → 610 | re-measured at #1192's (`#hard-stop` 2/5) wrap gate: +1 (`captured: None` in the `host_activity` literal for the new `AgentCaptured` source). No other `#hard-stop` node touches this file; split deferred to the post-stack follow-up so all four of #1192's over-budget files land in one coordinated restructure (see `docs/dev/todo/2026-12-11-hard-stop-n2-oversized-files-deferred-to-post-stack.md`) |

## What the tool found

The file did not exist at the PR's merge-base; #1127 created it with the event type, the ten text
forms, the diff/debounce state machine and the publisher loop in one module (608 production lines).

## Why it matters here

Three concerns with different change rhythms share one file: the operator-facing text forms (change
with wording feedback), the pure diff (change with roster semantics), and the publisher's runtime
behaviour (change with daemon wiring). Every one of them will pull reviews across the others.

## What would close it

A `/code-restructuring` split into `activity.rs` (types + `host_event_text` + `host_activity`),
`activity_diff.rs` (`diff_roster_views`, `UnreachableDebounce`), `activity_publisher.rs`
(`HostActivityPublisher`), with the green baseline and the same green after. Deferred **by operator
instruction** in #1127's wrap ("no code restructuring or large-file split — write a deferral record
instead"); the PR that touches this file next should take the split before growing it further.

## Verified by hand

2026-12-06 — counted directly from the file at HEAD (`a39a04572`); no test module, so the
production count is the whole file. The three named concerns are the file's actual sections.
