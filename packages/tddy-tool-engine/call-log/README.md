# tddy-tool-engine-call-log

A library part of [`tddy-tool-engine`](../README.md): the log of the tool calls a session ran,
`tool-calls.jsonl` under its session directory, every disk reach through the filesystem port it is
handed.

It runs no tool: the session host and the exec-tool family append to it and read it.
