# oversized-file: listener.rs

**Location:** `packages/tddy-toolcall/src/toolcall/listener.rs`
**Category:** oversized-file
**Detected:** 2026-09-23 — `/pr-wrap` step 3.5 file-length gate on #522 (`#carve` 12/14), production lines counted to the first `#[cfg(test)]`
**Metrics:** **799 production lines** (2026-12-30; 671 at detection) · budget 500 · **1.60× over**
**Thresholds breached:** length 799 > 500
**Restructure:** not designed
**Status:** Open — regressed 2026-10-26 (766 → 879 in #758, `#start-parity` 9/9, the universal-start verbs; deferred by developer instruction) — **unclaimed**
**Moved:** 2026-09-23 — from `packages/tddy-core/src/toolcall/listener.rs` by `#carve` 12/14 (PR #522), with `git mv`
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seam table is a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-23 | 671 | first detection, at the file's new home. The size is inherited from `tddy-core`, not grown: no line of the file changed |
| 2026-09-24 | 676 | 671 on the merge-base with `origin/master` (`4e7157d2`) → 676 after #509 (`#keyring` 2/9): the `RequestTransport::UnixSocket` stamp at the listener's `from_duplex` call, wrapped by rustfmt. Grown; decomposition deferred with the developer's consent (`docs/dev/todo/2026-09-24-keyring-desktop-login-grew-thirteen-over-budget-files.md`). First `#[cfg(test)]` now at L677 |
| 2026-10-08 | 766 | 676 on `origin/master` → 766 after `#keyring` 9/9 (#516); split deferred with the developer's consent — see the backlog entry "`#keyring` 9/9 left files over the 500-production-line budget" (2026-10-08): +90, the `github-token` verb's request and response dispatch in `impl ToolcallRpcService` (seam B above). Count: production lines to the first `#[cfg(test)]` |
| 2026-10-26 | 879 | **regressed.** 766 at the base of #758 (`#start-parity` 9/9) → 879 (+113): the three universal-start methods on `ConversationSpawnHandler` (default bodies refusing), `json_answer`, and `impl ToolcallRpcService`'s `StartConversation` / `ConversationStartStatus` / `ConversationStartCancel` dispatch and handlers (seam B). Split deferred by developer instruction (code issues recorded, not solved, in the `#start-parity` stack) |
| 2026-11-22 | 881 → 833 | **better, not clean** in #1002 (`#workqueue` 1/14): the `ChildSpawnHandler` trait, the `SpawnChild` dispatch arm and handler, and the `with_child_spawn_handler` builder deleted with the spawn-child seam |
| 2026-12-10 | 828 → 868 | #1191 (`#key-unlock` 4/7): the `ssh-key` verb beside `github-token` — the `ListenerHandlers.ssh_key` field, the `SshKey` dispatch arm, `handle_ssh_key`, and the `with_ssh_key_handler` builder (+40, measured to the first `#[cfg(test)]` on this branch). Still over budget; the split stays deferred — a dependent of this PR (n5, the daemon's own git) acts on the same listener, so a restructure here would cascade through its diff |
| 2026-12-26 | 875 | **worse** by 7 (868 → 875): `#flat-deps` 6/15 (#1376) passes the filesystem port. Split deferred, see the PR |
| 2026-12-26 | 875 → 878 | **regressed** by 3 in #1374 (`#flat-deps` 4/15): the listener reads the installed framing and hands it to `accept_loop`. Signature threading only; recorded, not split (rule 10 treatment `none` for this PR) |
| 2026-12-26 | 859 | **better, not clean** by `#flat-deps` 9/15 (#1379): 878 → 859. Passing the `Fs` port grew the file, so the toolcall debug log moved to `toolcall/log_file.rs`, and `accept_loop` now takes a service factory instead of the service's parts |
| 2026-12-30 | 805 -> 799 | **better, not clean** by #1606 (`#flat-t4` 57): the listener answers `list-actions` / `invoke-action` through the `SessionActionEngine` port. The count before (805) is measured on `origin/master`, to the first `#[cfg(test)]`. Still over budget |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | listener start-up: the spawn-handler traits, both `start_toolcall_listener` variants, `start_toolcall_listener_with_conversation_handler`, `accept_loop` (L23–205) | ~185 |
| B | `impl ToolcallRpcService`, split by RPC family: submit/ask/approve, actions, build (L206–627) | ~420 |
| C | `handle_build_request` (L628–671) | ~45 |

The toolcall debug log is already out (`toolcall/log_file.rs`). Seam A alone no longer brings it under budget; it needs seam B too. Prove the seams with `restructure check --deep` before applying them.
