# 2026-12-06 — n3 `eval-browser`: the eval's approval and run bodies on the window request path

**Type:** Feature

`proto/app_debug.proto` gains the eval's half of the daemon→page request path (`#app-debug` n3):

- `WindowRequest.approve_eval` — `ApproveEval { script, session_id, session_name, project_id,
  principal }`, the approval prompt's content: the page shows all of it, warns that the script runs
  with the operator's sign-in, focuses Deny, and answers `EvalApproval` — or nothing, which the
  daemon treats as denied after 60 s. A framed page denies at once.
- `WindowRequest.run_approved_eval` — `RunApprovedEval { approval_request_id }`, run only after an
  approval, naming the approval request's own id.
- `AnswerRequest` gains `EvalApproval { approved }` and `EvalResult { value_json | error }`.

The approval phase is two requests, each single-use, because a request is answered once — one
request cannot carry both the decision and the result. Both generated TypeScript surfaces
(`tddy-client-web/src/gen`, `tddy-rust-typescript-tests/gen`) regenerated from it.
