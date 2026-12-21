# 2026-12-20 — A session start keeps its progress as its task's tagged log

A streamed session start is a kept, labelled task whose line log tells its steps, clone progress,
remote calls and end as tagged lines (`TaskLogLine.tag`: a kind such as `start.step` plus string
attributes). The task's result names the session it created (`{"session_id": …}`), so a start is
readable through `ReadTaskOutput` and `WatchTask` by anyone who can address the host that ran it —
not only by whoever holds its stream. The full description is
[background tasks § Session starts run as tasks](../background-tasks.md); the log surface is
[the task line log](../../../../packages/tddy-task/docs/task-log.md). Shipped in
[#1268](https://github.com/uppin/tddy-coder/pull/1268) (`#start-tab` 1/8).
