# `move_module_to_crate` into a crate that already depends on the origin leaves a broken tree

**Status:** Open
**Recorded:** 2027-01-01, PR #1672 (`#flat-t4` 54g)

Moving `tddy-acp`'s `mapping` into `tddy-coder`, which depended on `tddy-acp`, `apply` wrote the move and then failed its
compile gate. `check --deep` had reported `no findings`. Three defects:

1. The destination is given a dependency on itself.

   ```toml
   # packages/tddy-coder/Cargo.toml
   tddy-coder = { path = "" }
   ```

   ```starlark
   # packages/tddy-coder/BUILD.bazel, in `deps`
   "//packages/tddy-coder",
   ```

2. A caller inside the destination is re-pointed to the crate's extern name, not `crate::`.

   ```rust
   // packages/tddy-coder/src/acp_host.rs
   tddy_coder::mapping::session_update_to_presenter_event(&args.update) // expected crate::mapping::...
   ```

3. A grouped `use` of the moved module in the destination is not re-pointed at all, and the survey counts one caller.

   ```rust
   // packages/tddy-coder/src/acp_agent.rs, unchanged by the move
   use tddy_acp::mapping::{
       execution_status_to_stop_reason, presenter_event_to_session_update,
       progress_event_to_session_update,
   };
   ```
