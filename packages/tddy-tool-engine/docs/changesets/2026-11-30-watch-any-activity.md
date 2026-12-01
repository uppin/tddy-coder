# 2026-11-30 — The watch tools take the `activity` kind and its filter

**Type:** Feature

`WATCH_KINDS` gains `activity` (11 kinds). `CreateSessionWatch` takes an optional `activity` object
(`tool_names`, `statuses` — `completed`/`error`, `text` — a regular expression matched per line over
a call's input and output, `paths` — path prefixes), passed through to the daemon, which validates
it: a `text` that does not compile refuses the watch. `WaitSessionWatchEvents` takes the same
argument to narrow one call further than its watches — what it does not pick stays pending. The
tool descriptions say what an activity event carries, that it is recorded only while a watch asks,
and that it never wakes. `WatchRequest` and `WatchStreamRequest` carry the filter as the call named
it (`Option<Value>`); both dropped `Eq` — a `Value` compares by `PartialEq` only. The tool tests
cover the pass-through, the refusals and the filter's ride to the port.
