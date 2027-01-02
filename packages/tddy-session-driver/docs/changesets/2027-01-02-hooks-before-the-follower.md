# 2027-01-02 — Hooks fired before the log is followed are all delivered

**Type:** Fix

A follower told the bytes already in its log as a backlog and folded their status hooks into the last one.
The session driver follows a log it has just created, so the hooks an agent fired before the follower first
asked the log's size were lost to `read_hooks`: a whole turn read as its `Stop`.

`RemoteHookFollower::start` reads a log from its first byte and delivers every hook it holds.
`start_resuming`, which the daemon uses, still catches a backlog up.
