# 2027-01-01 — A crate that only tests a moved module gains a dev-dependency

**Type:** Fix

- `move_module_to_crate` and `move_cluster_to_crate` gave every crate they re-pointed a caller in a
  `[dependencies]` line on the destination (`deps`). A crate that names the module only in its tests now gains
  it in `[dev-dependencies]` (`dev_deps`), and nothing when it already has either. The same holds for a module
  moved into an interface.
- Resolves "A crate move gives a caller that only tests the moved module a production dependency" (2027-01-01).
