# oversized-file: owner_socket.rs

**Location:** `packages/tddy-daemon-kernel/src/owner_socket.rs`
**Category:** oversized-file
**Detected:** 2026-12-21 by the `/pr-wrap` step 3.5 file-length gate on `fix/supervisor-user-socket-fsuid`, counting production lines up to the first `#[cfg(test)]`
**Metrics:** **519 production lines** · budget 500 · **1.04× over**
**Thresholds breached:** length 519 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified**: the line count is measured by script, and the seam table below comes from a first read of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-21 | 519 | First detection. `fix/supervisor-user-socket-fsuid` touched the file but did not grow its production code (519 → 519); it added only tests, below the `#[cfg(test)]` |

## What would close it: candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A: binding a socket the daemon owns | `bind_owner_only(_on)`, `socket_parent_dirs_on`, `undo(_on)`, `ensure_dir(_on)`, `clear_stale_socket(_on)`, `chown` (L104–350) | ~245 |
| B: adopting a handed-over descriptor | `descriptors_named`, `adopt_descriptor(_on)`, `vet(_on)`, `descriptor_owner_mode`, `require_listening` (L58–87, L351–520) | ~200 |

A split along A/B would bring each half well under budget. Prove the seams with `restructure check --deep` before applying them.
