# tddy-usage-records

A library part of [`tddy-usage`](../README.md): the codecs of the two files a session keeps for usage
accounting, every disk reach through the filesystem port it is handed.

- `usage-context.json` — what the session's launch knew about where its agent keeps its files.
- `usage-conversations.jsonl` — the conversations the session opened besides its main one.

It evaluates nothing: that is `tddy-usage`, behind the `UsageAccounting` port of `tddy-usage/api`.
