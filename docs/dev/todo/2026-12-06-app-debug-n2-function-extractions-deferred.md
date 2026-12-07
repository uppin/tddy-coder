# 2026-12-06 — n2 `logs` deferred its function-extraction cleanups (operator directed no restructuring)

**Category:** Code quality (function length / duplication)
**Source:** `#app-debug` n2 (`logs`, PR #1161), `/analyze-clean-code` during `/pr-wrap`

`/analyze-clean-code` scored the change **F** with four "must refactor" items **introduced by this
change** and two pre-existing ones. The operator directed the run to do **no restructuring or file
splits** and record deferrals instead, so none was applied:

- `packages/tddy-app-debug/src/pump.rs` — `RequestPump::send` (~67 lines) and
  `RequestPump::dispatch` (~72 lines, 5 parameters): the refuse pattern (build `Refusal` →
  `audit_outcome` → `Err`) repeats six times; extract a `refuse` helper and an admission context
  struct. (New in this change.)
- `packages/tddy-daemon-rpc/src/exec_tool/app_debug.rs` — `ServedAppDebug::ask_the_window`
  (~61 lines): the three `Ok(Answer::…)` arms duplicate the finish-and-return shape; extract
  `finish_admitted(outcome, result)` per answer kind. (New in this change.)
- `packages/tddy-client-web/src/appDebug/logCapture.ts` — `createLogCapture` (~80 lines): extract
  the hook install/uninstall into a local `makeHooks` helper; the returned interface is unchanged.
  (New in this change.)
- `packages/tddy-app-debug/src/service.rs` — **pre-existing**: the caller-resolution/agent-refusal
  preamble is copy-pasted across all five RPC methods (~20 lines each); extracting one
  `resolve_operator` helper fixes `attach_window` (~74), `set_session_grant` (~93),
  `list_session_grants` (~47), `list_audit_entries` (~55) and `answer_request` (~56) at once.
  `packages/tddy-app-debug/src/lib.rs` — `apply_settings` (~59, pre-existing) shares the shape.

**Why deferred:** operator instruction for this run — no restructuring or file splits, recorded
instead. The extractions are behaviour-preserving but touch code n3–n5 stack on.

**What closing it takes:** a refactor-only changeset applying the four new-code extractions and the
shared `resolve_operator` preamble helper, green before and after (`./test -p tddy-app-debug`,
`-p tddy-daemon-rpc` on CI), with no signature changes. Also worth naming the magic values then:
`PumpLimits::default`'s 10 s/16/10, the 1 s rate window, and the `"tddy:"` prefix literal.
