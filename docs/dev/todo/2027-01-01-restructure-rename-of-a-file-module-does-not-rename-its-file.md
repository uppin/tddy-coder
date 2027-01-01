# `rename_symbol` on a module that has its own file does not rename the file

**Status:** Open
**Recorded:** 2027-01-01, PR #1672 (`#flat-t4` 54g)

A `range` anchor on `mapping` in `pub mod mapping;`, with `"name":"acp_mapping"`. `check --deep` reported `no findings`.
`apply` rewrote the declaration and the paths, left `src/mapping.rs` where it was, and failed its compile gate:

```rust
// packages/tddy-acp/src/lib.rs
pub mod acp_mapping; // error[E0583]: file not found for module `acp_mapping`
```

rust-analyzer asks for the file rename as a resource operation beside its text edits; only the text edits were applied.
#1672 kept the module's name, `mapping`.
