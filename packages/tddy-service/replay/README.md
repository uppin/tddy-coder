# tddy-service-replay

**Class: library.** A session's replayable transcript:

- `acp_replay`: the format of `acp-transcript.jsonl`, the merge with `agent-activity.jsonl`, paging, one
  tool call's bodies, and the transcript's frame builders.
- `subagent_conversation_replay`: a subagent conversation's own transcript, and the one entry the
  session's transcript folds it into.
- `convert_acp`: the builders of the ACP frames, written on the message types alone.

Every file access goes through the `tddy_fs_contract::Fs` port a caller passes in. It keeps nothing
between calls.
