# Initial discovery — flat-t4 WS1 (#flat-t4 23)

Pass-1 evidence, gathered on master `52db705efa` (working tree at `f5a59a8ac7`, one commit behind). Companion to `2026-12-29-flat-t4-worktree-service-api.md`; copied here in full per the streak document rule, not linked from any other node's document.

## Exploration 1 — the edge and its current shape

- Rows (files verified present in `tools/flat-dependencies/allowlist/`): P37 `tddy-agent-launch` -> `tddy-worktree-service`, P120 `tddy-daemon-livekit` -> `tddy-worktree-service`, P153 `tddy-daemon-rpc` -> `tddy-worktree-service`, P187 `tddy-host-roster` -> `tddy-worktree-service`, P195 `tddy-host-service` -> `tddy-worktree-service`, P256 `tddy-session-activity` -> `tddy-worktree-service`, P271 `tddy-session-agents` -> `tddy-worktree-service`, P278 `tddy-session-files` -> `tddy-worktree-service`, P316 `tddy-session-lifecycle` -> `tddy-worktree-service`, P335 `tddy-session-split` -> `tddy-worktree-service`, P370 `tddy-tool-engine` -> `tddy-worktree-service`.
- Classes from `tools/flat-dependencies/crates.json`: every crate named in the changeset was checked; all are `deep_module` unless the changeset says otherwise, and injectors are `wiring`.
- Sizes from `python3 tools/flat-dependencies/lines.py` on the planning tree (production lines): `tddy-host-service` 11,604, `tddy-session-lifecycle` 19,697, `tddy-agent-launch` 35,950, `tddy-code-restructuring` 41,588, `tddy-worktree-service` 6,180, `tddy-telegram-control` 6,614, `tddy-coding-agent-specs` 3,528, `tddy-daemon-livekit` 5,564. A target over 10,000 states treatment `none` in its changeset with the reason.
- Existing apis (verified `packages/<crate>/api/BUILD.bazel`): `tddy-github`, `tddy-agent-backend`, `tddy-discovery`, `tddy-lsp`, `tddy-livekit`, `tddy-session-activity`, `tddy-session-catalog`, `tddy-projects`, `tddy-daemon-kernel` and others from tranches 1-4. No api yet: `tddy-worktree-service`, `tddy-host-service`, `tddy-session-lifecycle`, `tddy-git` (created by #1572), `tddy-session-files` (created by #1570), `tddy-core` (facade, no api by design).
- Caller usage was sampled with `grep -rn` over each caller's `src`/`tests` for the target's crate paths; the per-node grouping in the changeset's `## Plan` step 1 is that sample. File:line citations are re-verified by the executor on current master before editing (master moves under this tranche).

## Conclusions

The cut follows the landed pattern of nodes 1-14: values and pure rules to the owner's `:api`, I/O behind a port trait in that api, implementation injected by wiring, suites that need a real second module in a `whole/wiring-tests` part. No new allowlist row, no `tddy_core::` path, no behaviour change.
