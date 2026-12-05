# 2026-12-04 — `extract_method` generates a by-value `mut self` receiver and passes a `&mut` local where the callee takes the value

**Category:** Engine defect (`extract_method` signature generation)
**Found in:** PR #1135 (`#bounds` 3/13, `feature/bounds/home-snapshot`), extracting
`SessionRoomPoll::finish_measured_tick` from `SessionRoomPoll::run`
(`packages/tddy-daemon-livekit/src/session_room.rs`)
**Owner:** unassigned — engine fix in `tddy-tools restructure`

## What happens

The extracted range sits inside a method whose receiver is `mut self` (the poll loop owns its
state) and reads/writes an outer local `failed_metadata_writes: u32` that the range passes by
value to `announce(measured, failed_metadata_writes)` and then reassigns.

Input block (abridged from `SessionRoomPoll::run`):

```rust
async fn run(mut self) {
    let mut failed_metadata_writes = 0u32;
    loop {
        // … measure …
        // ---- extracted range starts here ----
        let head_commit = measured.snapshot.head_commit.clone();
        if self.previous_wip_tree.is_empty() {
            self.seed_uncommitted_state(&measured.snapshot).await;
        }
        let mut recorded_delta_seq = None;
        if measured.snapshot != self.previous {
            let announced = self.announce(measured, failed_metadata_writes).await;
            recorded_delta_seq = announced.delta_seq;
            if announced.metadata_written {
                failed_metadata_writes = 0;
            } else {
                failed_metadata_writes = failed_metadata_writes.saturating_add(1);
            }
        }
        self.broadcast_new_activity(log, recorded_delta_seq, &head_commit).await;
        // ---- extracted range ends here ----
    }
}
```

The engine generates:

```rust
async fn finish_measured_tick(mut self, failed_metadata_writes: &mut u32, log: Option<Vec<AgentActivityRecord>>, measured: MeasuredWorktree) {
    // …
    let announced = self.announce(measured, failed_metadata_writes).await; // E0308: expected u32, found &mut u32
    // …
}
```

Two defects in the generated signature and its uses:

1. **By-value `mut self` receiver.** The new method takes the poll loop's state by value, so the
   caller in the loop (`self.finish_measured_tick(&mut failed_metadata_writes, log, measured)`)
   cannot keep iterating. The correct receiver is `&mut self`.
2. **`&mut u32` passed where `u32` is expected.** The outer local becomes a `&mut u32` parameter
   (correctly — the range reassigns it, and the generated assignments are dereferenced), but the
   pre-existing call `announce(measured, failed_metadata_writes)` is carried over unchanged, so
   it passes the `&mut u32` to a `u32` parameter (E0308). The call must dereference:
   `announce(measured, *failed_metadata_writes)`.

The move itself is statement-identical: `restructure verify --against HEAD` accounts for every
statement, with the only deltas being the three dereferenced statements, the new signature, and
the call site. The apply's compile gate fails (E0308 ×2, lib and lib test), and the tree is left
with the edits on disk.

## Workaround used

Per the operator's ruling on PR #1135 (2026-12-04): after the engine move, hand-fix only the
generated signature — `mut self` → `&mut self` and `failed_metadata_writes` →
`*failed_metadata_writes` at the `announce` call. No other line of the moved block was touched.
This matches the existing rule that post-move corrections which only make the tree build (use
lines, `super::` paths, visibility, type qualification) may be done by hand.

## Wanted

- `extract_method` writes a `&mut self` receiver when the source method's `self` is borrowed-or-
  owned state the caller keeps using (at minimum: when the extracted method is called from a
  loop over `self`), or refuses with that reason instead of generating a by-value receiver.
- `extract_method` dereferences a `&mut` parameter at pre-existing call sites that take the
  value by copy, the way it already dereferences the generated assignments.
- Both are fixed in the engine; until then, the two-token hand correction above is the sanctioned
  workaround and must stay limited to the generated signature.
