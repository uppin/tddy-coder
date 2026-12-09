# 2026-12-09 — The askpass wire is deleted

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

`proto/askpass.proto` (`AskpassService/Prompt`, its messages) and `proto::askpass::PROMPT_PATH`
are deleted with the loopback route; the generated TypeScript is regenerated without them.
