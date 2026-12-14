# 2026-12-14 — CI on #1237/#1238 did not surface `start_session_args_parity`

**Category:** Future enhancement (found while cascading `#host-launch` after #1237's late fix)
**Source:** `packages/tddy-tool-engine/tests/start_session_args_parity.rs`, `scripts/nextest-windowed.ts`, `docs/dev/guides/ci.md`

The parity suite reads `StartSessionRequest`'s fields from the compiled descriptor and
requires each one to be offered by `StartSession`, context-filled, or withheld with a
reason. It failed locally on #1238's head `1ea12d57f` —
`every_start_session_request_field_is_offered_context_filled_or_withheld` named
`legacy_connect`, the field #1237 added to the proto — and passed 4/4 on #1237's head
`c4b183222`, where #1237's own fix offered the field in the tool schema. Both PRs
reported fully green CI (Rust tests 15,789/15,789 on #1238), so whichever leg should
have run `tddy-tool-engine`'s `start_session_args_parity` target on #1238 either did
not run it or did not report it, and the stacked successors inherited the gap silently.

**What would close it:** find why the parity target did not run (or did not fail the
run) on #1238 — the nextest window/shard selection, a filterset, or a package-batch
boundary — and change that selection so a workspace test target cannot be skipped
silently, with the parity suite named in the verification.
