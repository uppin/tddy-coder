# A crate move can leave the tail of a re-pointed `pub use` on its line

**Status:** Open
**Recorded:** 2027-01-01, PR #1670 (`#flat-t4` 67), engine built from `f13361df3`

After `transports` and `confinement` had moved into `tddy-coding-subagent/api`, moving `catalog` there (one
`move_module_to_crate`, `check --deep` with `no findings`) rewrote a re-export of `src/lib.rs` wrongly:

```rust
// before
pub use catalog::{coding_agent_defs_from, CodingAgentDef};
// after apply
pub use tddy_coding_subagent_api::api::catalog::{coding_agent_defs_from, CodingAgentDef};ent_defs_from, CodingAgentDef};
```

`apply` then failed its compile gate and left the edits and its journal. The line was corrected by hand.
