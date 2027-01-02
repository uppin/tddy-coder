# 2027-01-02 — the session tool families are a library part of the tool engine (#flat-t4 85b)

The tool families of a session that are only names, definitions, arguments, offering rules and a call to a port
trait moved from `tddy-tool-engine` to the library part `tddy-tool-engine/session-tools`, and `ToolDef` and
`ToolOutcome` moved from its api to the contract part `tddy-tool-engine/contract`. No re-export is left behind.
Every tool name, schema, description, refusal text and offered list is unchanged. No allowlist row is cut:
P151 (`tddy-daemon-rpc` to `tddy-tool-engine`) is cut by the slice after this one.

## Decisions

- A library part, not more types and ports in the interface: these families do no I/O of their own and hold no
  state. `work_queue_access` says who may use a queue, as `tddy-worktree-service/rules` holds rules of that kind.
- A contract part for the two shared values, so that a package naming only `ToolOutcome` or `ToolDef` is not
  rebuilt by an edit of a work tool.
- The work queue's caller classification takes a `SessionRecordReader`, because a library may not name the
  changeset interface. Each caller passes the reader called before, with the same conversion of its error.
- `REQUEST_PATH_ACCESS_TOOL` moved with the path access tools.
- The restructure engine moved `work_item_annotation_tools` and `work_item_commit_flow_tools`. Every other
  move is a hand move (operator, 2027-01-02): a module move took about 12 minutes on a loaded host, mostly the
  apply's Bazel gates, with 18 left on a change other work waited for. It was not a rust-analyzer failure.
- The tests that need a real session record reader or the engine's `StartSession` attachment type stay with the
  engine, by name: `tests/work_queue_caller_records.rs` and `tests/session_file_attachment.rs`.
