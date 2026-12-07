# 2026-12-06 — n3 `eval-browser`: the approval phase and `run_eval`

**Type:** Feature

The eval's daemon side (`#app-debug` n3), over n2's pump:

- `eval.rs` — `run_eval(tools, admitted, EvalCall)`: refuses a script over `SCRIPT_CAP_BYTES`
  (16 KiB) before the operator is asked; asks the window with `ApproveEval` under
  `APPROVAL_DEADLINE` (60 s); only when approved runs via `RunApprovedEval` naming the approval's
  own minted request id, under `RUN_DEADLINE` (10 s); refuses a result over `RESULT_CAP_BYTES`
  (64 KiB) instead of truncating it. A denial is audited `denied` and refused
  `permission_denied`; a settled error is the tool's error, audited `failed`; a value is audited
  `completed`. The eval never re-decides the gate; the pump audits its own refusals.
- `pump.rs` — `RequestPump::send_with_deadline`, a request under its own deadline instead of
  `PumpLimits::deadline` (the eval's approval waits 60 s, its run 10 s); every other pump rule is
  unchanged, and `send` delegates to it.
- `sessions.rs` — `SessionFacts` carries the session's display name (the `.session.yaml`
  `display_name`, or the session id when it carries none), so the approval prompt names the session
  that asks.

The gate, the audit shape and the request path are n1's and n2's, unchanged.
