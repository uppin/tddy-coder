# Per-session process metrics - PRD

**Date**: 2026-12-06
**PRD Type**: Feature (observability)
**Streak**: `#bounds` n17 — standalone PR on `master`

## Affected Features

- **Primary Feature**: [Daemon settings § Resource history](../daemon-settings.md#resource-history-metrics_store)
  — the daemon's sampler records, beside its own process, the processes of every live session on this
  host.
- **Related Feature**: [Daemon settings § Reading the history](../daemon-settings.md#reading-the-history--the-orchestrators-metrics-tools)
  — the new series are read through the existing `ListMetricSeries` / `QueryMetric` tools; the tools
  themselves do not change.

## Summary

Every tick of the resource-history sampler (60 s by default) records, **per live session**, the memory
and CPU time of the processes that session runs — the agent and everything it started: shells,
builds, tests, language servers. Each session gets a footprint, a resident-memory, a CPU-time and a
process-count series, and its five heaviest processes are recorded individually with their pid,
parent pid and command, so the hierarchy behind a number can be read back. It works the same on
macOS (Tddy Desktop) and Linux, by walking the process tree from each session's root process.

## Background

**2026-12-06, frozen Cursor agents.** Two `cursor-cli` sessions froze while the host was in critical
memory pressure; one was reported at ~50 GB in Activity Monitor on a 32 GB machine. The peer-reviewed
post-mortem (PR #1167, `docs/dev/todo/2026-12-06-frozen-cursor-session-postmortem-review.md`) could not
establish which process grew, or when: **"tddy's metrics store has no per-child series."** It made
per-session memory monitoring a P0, with one correction: **measure `phys_footprint`, not RSS.** RSS
under-reports compressed and swapped memory badly on macOS (one agent read 273 MB RSS against a
354 MB footprint plus 90 MB compressed), and Activity Monitor's Memory column *is* the footprint.

**#bounds so far.** #1139 gave the daemon a week of resource history, but only of itself. #1144 made
that history readable by orchestrators. This node adds the sessions.

## Proposed Changes

### What's Changing

**1. Each live local session is sampled on every tick.**
- The session's **roots** are its agent process plus the session's own shell terminals:
  - a PTY-run agent: the agent process the daemon spawned;
  - a tmux-run agent: the **pane** process (the agent), not the tmux client the daemon holds. It is
    read from the session's `.session.yaml` `pid` and accepted only when its start time equals the
    pane start `tabs.yaml` recorded at launch. A mismatch means the pid now names another process:
    the session is skipped and the skip is logged;
  - a tool session (`tddy-coder`): its process-tab pid;
  - a sandboxed session: its runner pid;
  - each of the session's shell terminals (`bash` kind).
- Sessions whose agent runs on another machine (a `target:` session — ssh or Coder) are **not**
  sampled: the local process is only the transport client.
- From the roots, the whole descendant tree is walked: on macOS with `proc_listchildpids` per level;
  on Linux with one scan of `/proc` per tick, which builds the parent map.

**2. Per-session series**, all labelled `session=<session id>` and `source=walk`:

| Series | Kind | Unit | Meaning |
|---|---|---|---|
| `session_memory_footprint_bytes` | gauge | bytes | **The primary memory signal.** macOS: Σ `ri_phys_footprint` (resident + compressed + swapped dirty memory — Activity Monitor's figure). Linux: Σ (`RssAnon` + `VmSwap`) |
| `session_rss_bytes` | gauge | bytes | Σ resident set size |
| `session_cpu_seconds_total` | counter | seconds | Σ (user + system) of the live processes, plus the user + system time of the children they have already reaped |
| `session_process_count` | gauge | count | processes in the tree |
| `session_process_footprint_bytes` | gauge | bytes | the 5 largest processes by footprint, each labelled additionally `pid`, `ppid`, `command` |
| `session_process_rss_bytes` | gauge | bytes | the same 5 processes' resident size, same labels |

**3. A switch in `metrics_store:`** (operator requirement, 2026-12-06):

```yaml
metrics_store:
  session_processes: true   # default; false walks no session process tree
```

When `false`, the sampler walks no process tree, asks the session host for no roots, and records no
`session_*` series; the daemon's own series are unaffected. When `metrics_store.enabled` is `false`
nothing is recorded at all, whatever this says. Like the rest of the section it applies at startup
only. It is documented in [Daemon settings § Resource history](../daemon-settings.md#resource-history-metrics_store).

**4. Failures are per session, never partial.** A session whose root has exited, or whose tree
cannot be read (a process of another user the daemon may not inspect), records **nothing** that tick
and is logged; the other sessions and the daemon's own series are still recorded. A process that
exits between being listed and being read is simply no longer in the tree.

### What's Staying the Same

- The sampler's interval, retention and day files; `metrics_store:` gains only `session_processes`.
- The daemon's own series (`process_*`, tasks, disk, limits).
- `ListMetricSeries` and `QueryMetric`: the new series appear in them with no change.
- No cap, alert or kill is attached to the series (the post-mortem's R2 cap, R5 stall watchdog and
  M1 forensics are separate work).

### Deliberately not in this change

- **Cgroup scopes.** The operator-approved design reads a session's cgroup scope (`memory.current`,
  `memory.peak`, `cpu.stat`) where one exists. **None exists today:** the daemon never creates a
  session scope (`docs/dev/todo/2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md`),
  CLI agents are spawned by the daemon itself even under the supervisor, and the Linux jail scopes are
  not tied to a session. Operator decision 2026-12-06: walk only now; the cgroup reader becomes part
  of that follow-up, which makes the session's scope its metrics root (`source=cgroup`). Until then,
  a process that leaves the tree (double-forked daemons such as a build server) is not counted.
- tmux **tab** panes (the agent's extra tmux-run tabs): their panes live under the tmux server, not
  under any root above. Recorded as a follow-up.

## Impact Analysis

### Technical Impact

- `tddy-metrics`: a process-tree reader for any pid (today it reads only itself), using `libc`,
  already a dependency. No new crate.
- `tddy-metrics-store`: a new sample source; `daemon_store` takes the sessions' roots.
- `tddy-session-lifecycle`: answers each live session's roots.
- `tddy-daemon-kernel`: `MetricsStoreConfig.session_processes` (default `true`).
- `tddy-daemon`: wiring only — hands the roots to the store, or not, by the switch.
- Cost per tick: one tree walk per live session (a few hundred syscalls for a session running a
  build), one `.session.yaml` + `tabs.yaml` read per tmux-run session. Series growth: 4 per session
  plus 2 per process that ever reaches a session's top five.

### User Impact

- An operator or orchestrator can answer "which session — and which process in it — was using the
  memory at 10:40?" from `QueryMetric`, after the fact, on Desktop and Linux.

## Implementation Plan

One standalone PR (`feature/bounds/session-process-metrics`): the plan, then the contract (surface +
failing tests), then the implementation. See the changeset
`docs/dev/1-WIP/2026-12-06-bounds-session-process-metrics.md`.

## Acceptance Criteria

- [ ] A live session's agent, its children and grandchildren are counted in
      `session_process_count`, and their memory and CPU in the session's series, labelled
      `source=walk`.
- [ ] `session_memory_footprint_bytes` rises by at least the memory a process in the session
      dirties (macOS: `ri_phys_footprint`; Linux: `RssAnon` + `VmSwap`).
- [ ] CPU time a child spent before it exited and was reaped by a process in the tree stays in
      `session_cpu_seconds_total`.
- [ ] The five largest processes by footprint are recorded with `pid`, `ppid` and `command`, and the
      parent pids reproduce the tree.
- [ ] A tmux-run session is rooted at its pane process when the recorded start matches, and skipped
      (logged) when it does not.
- [ ] A session whose root has exited records nothing; other sessions and the daemon's own series are
      still recorded.
- [ ] A `target:` session is not sampled.
- [ ] The daemon's sampler records the live sessions the session host reports, on Linux and macOS.
- [ ] `metrics_store.session_processes` defaults to `true`; with `false` no roots are asked for, no
      tree is walked and no `session_*` series is recorded, while the daemon's own series still are.

## References

### Affected Features (Complete List)

- [Daemon settings](../daemon-settings.md) — § Resource history

### Related Documentation

- Post-mortem review: `docs/dev/todo/2026-12-06-frozen-cursor-session-postmortem-review.md` (PR #1167)
- `#bounds` metrics store (#1139) and metrics tools (#1144) changelog entries:
  [2026-12-05](../changelog/2026-12-05-bounds-metrics-store.md),
  [2026-12-06](../changelog/2026-12-06-bounds-metrics-tools.md)
