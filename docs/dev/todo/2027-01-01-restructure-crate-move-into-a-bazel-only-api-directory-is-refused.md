# `move_module_to_crate` refuses a crate's Bazel-only `api/` directory as a destination

**Status:** Open
**Recorded:** 2027-01-01, PR #1670 (`#flat-t4` 67), engine built from `85607e983`

An interface crate of this workspace is `packages/<crate>/api/`: a `BUILD.bazel`, a `lib.rs`, a `mod.rs` and the
modules, and no `Cargo.toml`. No move can go there.

```jsonl
{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coding-subagent/src/transports.rs","path":"transports"},"to":"packages/tddy-coding-subagent/api","reexport":"none"}
```

```text
plan is malformed: `packages/tddy-coding-subagent/api` is not a crate: packages/tddy-coding-subagent/api/Cargo.toml
could not be read (No such file or directory (os error 2)) — add `name` to create it
```

With `api/BUILD.bazel` and `api/lib.rs` written first, the message is the same. With `name` added it is
``plan is malformed: `packages/tddy-coding-subagent/api` is not empty``, and without those files `name` would create a
cargo crate, which an `api/` is not. The modules were moved by hand:

```bash
git mv packages/tddy-coding-subagent/src/transports.rs packages/tddy-coding-subagent/api/transports.rs
```
