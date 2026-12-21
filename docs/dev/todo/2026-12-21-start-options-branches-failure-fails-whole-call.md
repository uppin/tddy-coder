# 2026-12-21 — DescribeSessionStartOptions fails whole when its branch list fails

**Category:** Known defect
**Source:** found while diagnosing the supervised per-user socket bug on `radxa-cm5-io`
(`fix/supervisor-user-socket-fsuid`)

## What happens

`DescribeSessionStartOptions` ([`packages/tddy-tool-engine/src/start_options.rs`](../../../packages/tddy-tool-engine/src/start_options.rs))
answers several independent lists: agents, models, provider routes, SSH config hosts, derived hosts,
subagents, and the branches of the project's checkout on that host. Its own contract (the module docs
and the tool description) says that **a list that could not be answered is empty, and its
`*_unavailable` field says why**. That holds for `models`, `provider_routes`, `ssh_config_hosts` and
`derived_hosts`. It does not hold for `branches`, which has no `branches_unavailable`.

On a host where the checkout's `git branch -r` fails, the whole call fails, and the caller sees none
of the other lists. Seen on `radxa-cm5-io`, where git refused with *"detected dubious ownership in
repository"* because the checkout belongs to a different OS user from the one running git.

## Expected

Only the branch list is marked unavailable: `branches` is empty, a new `branches_unavailable`
carries git's reason (here, the dubious-ownership message), and every other list is answered as
usual, the same way a failed model listing is reported.

## Why deferred

Out of scope for the supervisor socket-ownership fix it was found beside. It is a separate defect,
in another crate (`tddy-tool-engine`, plus the proto/answer shape for the new field), and needs its
own failing test, one that runs the start-options call against a checkout whose `git branch -r`
fails.
