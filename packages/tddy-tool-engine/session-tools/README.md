# tddy-tool-engine-session-tools

A library part of [`tddy-tool-engine`](../README.md): the tool families of a session that are only
names, definitions, arguments, offering rules and a call to a port trait. Among them are the work
queue and work item tools, and the host, task, session file, session message and path access tools.

It does no I/O of its own and holds no state: the engine and the daemon hand it the filesystem port
and implement its ports.
