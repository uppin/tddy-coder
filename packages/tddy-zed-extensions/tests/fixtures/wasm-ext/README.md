# wasm-fixture (test fixture code extension)

A tiny Zed code extension, laid out as Zed lays out a dev extension (`extension.toml`, `Cargo.toml`,
`src/`) plus the compiled `extension.wasm` an install would put beside its manifest. The
`extension-wasm-command` suites run it through `tddy_zed_extensions::wasm`; no tddy build touches it
— it is its own Cargo workspace, outside tddy's, built with cargo only when the fixture is rebuilt.

`src/lib.rs` answers `language_server_command` per server id: `fake-ls` → whatever
`worktree.which("fake-ls")` finds; `downloading-ls` → calls `download_file`; `looping-ls` → never
returns.

| | |
|---|---|
| API | `zed_extension_api` 0.6.0 (WIT `since_v0.6.0`), `Cargo.lock` committed |
| Target | `wasm32-wasip2` (a WASI preview 2 component) |
| Toolchain | rustc 1.94.1 (`e408947bf 2026-03-25`) — the dev shell's, plus the `wasm32-wasip2` std from the flake's pinned `rust-overlay` |
| Size | 154,907 bytes |
| sha256 | `4971530753aebbfcc5d16adff7644b3791a984cb1113905d544e3936e0e26720` (two clean builds, identical) |

Rebuild (from this directory; the toolchain is the dev shell's rustc with the extra target): build a
toolchain of the flake's pinned `rust-overlay` with `targets = [ "wasm32-wasip2" ]` (`nix build` over
`pkgs.rust-bin.stable."1.94.1".default.override`, as the table above describes), put its `bin` first
on `PATH`, run its cargo over this directory's manifest with `--release --locked --target
wasm32-wasip2`, from a `CARGO_TARGET_DIR` of its own, then copy
`<target dir>/wasm32-wasip2/release/tddy_fixture_wasm_ext.wasm` over `extension.wasm`.

Change the source only together with the `.wasm`, and update the size and sha256 above.
