# 2027-01-01 — Restructure moves code that uses an item its crate re-exports from its own module

- `pub use module::Item;` in a crate root no longer makes `restructure` refuse a move of code or a test that
  names `the_crate::Item`. It used to take `module` for a crate nobody declares.

See [rust-code-restructuring.md](../rust-code-restructuring.md).
