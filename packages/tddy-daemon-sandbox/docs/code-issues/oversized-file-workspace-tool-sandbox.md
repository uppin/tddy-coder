# oversized-file: workspace_tool_sandbox.rs

**Location:** `packages/tddy-daemon-sandbox/src/workspace_tool_sandbox.rs`
**Category:** oversized-file
**Detected:** 2026-09-19 — `/pr-wrap` step 3.5 file-length gate
**Metrics:** **667 production lines** (2026-12-31, after #1624) · budget 500
**Thresholds breached:** length 667 > 500
**Restructure:** `extract_module --to_file` — single seam, designed, **passes a plain `check`**, not applied
**Status:** Open — regressed 2026-11-03 (+2 in #799); regressed 2026-11-26 (+24 in #1047, deferred to the post-stack sweep); deferred to the #agent-tools sweep node — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-19 | 590 | 522 → 571 for `stop_all()`, then → 590 for the registry `Drop` |
| 2026-09-26 | 614 | `ToolDispatchOutcome` added to the trait and its impl, and the trait doc rewritten to say why the distinction exists |
| 2026-09-26 | 660 | +46 for `host_ripgrep_dir` and the two grants that make `Grep` reachable inside a jail. Marked `FIXME(grep-in-jail)`; the real fix removes it again — see `docs/dev/todo/2026-09-26-grep-is-unreachable-inside-every-jail.md` |
| 2026-09-27 | 737 | +73 fixing the ripgrep grants: `which` reports a symlink into `Cellar`, `rg` links a Homebrew `libpcre2`, and the loader traverses a symlink farm the renderer canonicalizes away. Still `FIXME(grep-in-jail)`; PR #548 deletes all of it |
| 2026-10-01 | 739 | **worse** by 2 in PR #560 (`#agent-worktree` 1/4): the `conversation_id` parameter and its doc on the jail route's `execute_tool` request. Inside the standing deferral (PR #548 deletes the ripgrep block this file is over budget for) |
| 2026-10-22 | 741 | **worse** by 2 in PR #670 (`#provider-route` 9/9): `route: None` and its comment on the workspace tool jail's plan — the jail hosts no agent, so it takes no route. Inside the standing deferral |
| 2026-11-02 | 684 | **better** by 57 in PR #790 (`#agent-tools` 1/12): `host_ripgrep_grants`, `RipgrepGrants`, `binary_dependency_traversal_dirs` and their three `FIXME(grep-in-jail)` sites are deleted; the jail now lowers declared tools through `tddy_sandbox_recipes::tool_grants`. The provisioner gained tool resolution at jail start (`new`, `for_tddy_home`, `resolve_jail_tools`, `WORKSPACE_JAIL_TOOLS`). The standing deferral's premise (PR #548 deletes the ripgrep block) is void: the block is gone and the file is still over budget, so the seam below is what closes it |
| 2026-11-02 | 713 | **worse** by 29 in PR #792 (`#agent-tools` 3/12): `build_workspace_tool_plan` lowers its tools' network (`lower_network`, the shim port, `--egress-*` runner args, `loopback_allow_ports`, `NetworkSpec.egress` / `allow_oauth_inbound`). Not split: stack-shared with every `#agent-tools` node, deferred to after the stack lands |
| 2026-11-03 | 715 | **worse** by 2 in PR #799 (`#agent-tools` 10/12): the workspace tool jail's plan sets `context_dir` and `stdio`. Not split: deferred to the #agent-tools sweep node (developer) |
| 2026-11-26 | 715 → 739 (+24) | **worse** by 24 in #1047 (`#fs-port` 3/13): the jail-tree preparation and runner-path seams through the port (`_on` forms + `MemFs` behaviour test). Not split here: only this node touches this file in the stack, but the split buries the migration diff — deferred to the sweep node after the stack lands |
| 2026-12-26 | 743 | **worse** by 4 (739 → 743): `#flat-deps` 6/15 (#1376) passes the filesystem port. Split deferred, see the PR |
| 2026-12-26 | 745 | **worse** by 2 (743 → 745): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 739 | **better** by 6 (745 → 739): `#flat-deps` 14/15 (#1384) threads the `Fs` port through the provisioner (+11) and moves `canonical_on` / `canonical_exec` to `runner_paths.rs`. Still over budget; the designed seam below no longer includes those two |
| 2026-12-28 | 739 → 739 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |
| 2026-12-30 | 734 → 725 | **better** by 9 in #1592 (`#flat-t4` 27): `for_tddy_home` is gone, the composition root builds the provisioner. Still over budget, stays open |
| 2026-12-31 | 725 → 667 | **better** by 58 in #1624 (`#flat-t4` 66): `ToolDispatchOutcome`, `WorkspaceSandbox`, `WorkspaceSandboxSpec` and `WorkspaceSandboxProvisioner` moved to `tddy-daemon-sandbox/api`. Still over budget, stays open |

## What would close it — designed seam

**Seam:** contiguous run from `JAIL_READY_TIMEOUT` (~L293 at 684 lines) to the end of
`exchange_in_jail_tool_call`, the whole jail implementation — `JAIL_READY_TIMEOUT`,
`WORKSPACE_JAIL_TOOLS`, `JailedWorkspaceSandboxProvisioner` (with its tool resolution), `impl WorkspaceSandboxProvisioner for …`, `start_jail_channel`,
`prepare_jail_tree`, `canonical`, `canonical_exec`, `InJailChannel`, `JailedWorkspaceSandbox`,
`impl WorkspaceSandbox for …`, `impl Drop for …`, `exchange_in_jail_tool_call`.

**Operation:** `extract_module --to_file`, name `jailed_workspace_sandbox`, `reexport: "named"`.

**Estimate (re-derive):** the seam was ~263 lines at 571; with the provisioner's tool resolution it is
larger, and the parent lands well under 500. A single seam clears the budget.

**Verified:** this plan passes a plain (non-deep) `check` — `no findings`. It has **not** been proven
by `check --deep`, which is the real gate.

## Constraints a later session must know

Line numbers above are approximate (taken at 684 production lines, 2026-11-02). Re-derive them with `restructure anchors`; never carry hand-written coordinates across a
file edit.
