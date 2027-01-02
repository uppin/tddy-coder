# `restructure` refuses a file of an `api/` crate

**Status:** Open
**Recorded:** 2027-01-01, PR #1694 (`#flat-t4` 68).

Moving `AgentOutputSink` and `ProgressSink` out of the backend interface into `tddy-workflow`:

```
$ tddy-tools restructure anchors packages/tddy-agent-backend/api/backend.rs --items AgentOutputSink,ProgressSink
tddy-tools: the index daemon refused this run (InvalidArgument): plan is malformed:
packages/tddy-agent-backend/api/backend.rs is not under packages/tddy-agent-backend/src, so it is no module of the
package `tddy-agent-backend`
```

An `api/` tree is its own Bazel crate (`tddy_agent_backend_api`) beside `src/`, so an item of it cannot be anchored or
moved. The two types were moved by hand.

The same gap shows in `repoint_facade_imports`: it does not read `api/`, so a path whose owner is an interface crate is
left as written and has to be edited by hand.
