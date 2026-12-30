# Technology Stack

This document outlines the technology stack used in this project for consistent technology decisions.

## Core Technologies

1. **Rust** — Primary programming language for systems programming, performance, and memory safety
2. **Bazel** — Builds, tests and lints the Rust workspace; cargo is never run here (the `Cargo.toml`/`Cargo.lock` files are inputs Bazel's crate_universe reads, not a build system)
3. **Edition 2021** — Stable Rust edition (or latest stable when available)

## Development Tools & Build System

1. **Bazel** — Builds, tests, and lints the Rust workspace ([bazel.md](bazel.md))
2. **rustfmt** — Code formatting
3. **clippy** — Linting and idiomatic Rust suggestions

## Testing & Quality Assurance

1. **Bazel test** — Runs every unit and integration test, one process per test
2. **criterion** — Benchmarking for performance-critical code
3. **proptest** or **quickcheck** — Property-based testing
4. **mockall** — Mocking for unit tests

## Code Organization

### Monorepo Workspace

Root `Cargo.toml` defines the workspace. Rust crates live in `packages/`:

```
tddy-coder/
├── Cargo.toml              # Workspace manifest
├── Cargo.lock              # Shared lockfile
├── flake.nix               # Nix development shell (rustc, clippy, rust-analyzer; Bazel needs no shell)
├── packages/
│   ├── tddy-core/          # Core library (Presenter, Workflow, backends, changeset)
│   ├── tddy-tui/            # TUI View layer (ratatui, key_map, event_loop)
│   ├── tddy-coder/         # CLI binary (shared run logic with tddy-demo)
│   ├── tddy-demo/           # Demo binary (StubBackend, same TUI as tddy-coder)
│   └── tddy-permission/    # Permission MCP server
```

- **Build from root**: `scripts/bazel-run.sh build //packages/<pkg>:all` (one package) or `./release` (the shipped binaries); [bazel.md](bazel.md) is the reference
- **Test from root**: `./test -p <pkg>`
- **Add new crate**: Create `packages/{name}/` with `Cargo.toml` and add to workspace `members` in root `Cargo.toml`, then a `BUILD.bazel` ([bazel.md](bazel.md))

### Crate Layout

- **Binary crates**: `src/main.rs` for executables
- **Library crates**: `src/lib.rs` for reusable code
- **Integration tests**: `tests/` directory at crate root
- **Benchmarks**: `benches/` directory with criterion

### Crate Structure

```
my-crate/
├── Cargo.toml           # Manifest and dependencies
├── src/
│   ├── lib.rs           # Library root (or main.rs for binaries)
│   ├── module.rs        # Public modules
│   └── internal/        # Private implementation details
├── tests/               # Integration tests
│   └── integration_test.rs
└── benches/             # Benchmarks
    └── benchmark.rs
```

## Common Patterns

### Error Handling

- **thiserror** — Derive macros for library error types
- **anyhow** — Ergonomic error handling for applications
- Prefer `Result<T, E>` over panics in library code

### Async Runtime

- **tokio** — Async runtime for I/O-bound workloads
- **async-std** — Alternative async runtime (choose one per project)

### Serialization

- **serde** — Serialization/deserialization framework
- **serde_json** — JSON support

### Terminal UI (tddy-tui)

- **ratatui** — TUI framework for terminal layout and widgets (activity log, status bar, prompt bar)
- **crossterm** — Cross-platform terminal manipulation (raw mode, alternate screen, key events)
- **tddy-tui** — Separate package implementing `PresenterView`; maps keys to `UserIntent`, holds view-local state; tddy-coder and tddy-demo depend on it for TUI mode

### Logging & Observability

- **tracing** — Structured logging and instrumentation
- **tracing-subscriber** — Log output configuration

## Development Environment

- **Toolchain**: The Rust release Bazel pins (`MODULE.bazel`); the nix dev shell carries the same version
- **Format on save**: `scripts/bazel-lint.sh --fix-format` before commit
- **Lint**: `scripts/bazel-lint.sh //packages/<pkg>:all`, with `-D warnings` on CI
- **Documentation**: rust-analyzer's hover and go-to-definition in the editor

## Development Environment (Nix)

This project uses **Nix** for a reproducible development environment. Enter the shell:

```bash
nix develop
```

With **direnv**: add `use flake` to `.envrc`, run `direnv allow` once, and the environment loads automatically when you `cd` into the project.

The dev shell provides: `rustc`, `rustfmt`, `clippy`, `rust-analyzer` at the version Bazel pins. It isn't how this repo's Rust is built — Bazel is, and cargo is never run here.

### Per-machine Cargo config

Bazel doesn't read `~/.cargo/config.toml`, so nothing about this repo's build goes there. The committed `.cargo/config.toml` holds **only project-wide, portable settings** (currently the macOS `-ObjC` rustflags that libwebrtc requires). Anything tied to a specific machine — absolute paths, a local crates.io proxy — must **not** be committed, because it breaks every other clone and OS (a hard-coded `/Users/...` path, for example, makes the libwebrtc native build fail on Linux/CI).

Machine-specific settings for tools that do read cargo config (rust-analyzer, and the product's handling of users' cargo projects) belong in your **per-machine `~/.cargo/config.toml`**, never in the repo. Typical contents:

```toml
# ~/.cargo/config.toml — never committed

# Pre-extracted libwebrtc binaries for the livekit Rust SDK, so the native build
# skips the GitHub download. The tag must match webrtc-sys-build's WEBRTC_TAG
# (currently webrtc-a545de4). Point at the dir for YOUR platform:
[env]
# macOS:  LK_CUSTOM_WEBRTC = "/Users/<you>/.local/share/livekit-webrtc/mac-arm64-release"
# Linux:  LK_CUSTOM_WEBRTC = "/home/<you>/.local/share/livekit-webrtc/linux-x64-release"
LK_CUSTOM_WEBRTC = "/home/<you>/.local/share/livekit-webrtc/linux-x64-release"

# Optional: a local crates.io caching proxy, if you run one.
# [source.crates-io]
# replace-with = "crates-io-proxy"
# [source.crates-io-proxy]
# registry = "sparse+http://127.0.0.1:3080/index/"
```

Without `LK_CUSTOM_WEBRTC`, `webrtc-sys` downloads libwebrtc from the livekit GitHub release on the first build (needs network); with it, the build reuses the local copy.

## Commands Reference

Bazel builds this repository's Rust ([bazel.md](bazel.md) is the reference).

| Action | Command |
|--------|---------|
| Build (one package) | `scripts/bazel-run.sh build //packages/<pkg>:all` |
| Build (release) | `./release` |
| Test | `./test -p <pkg>` |
| Lint | `scripts/bazel-lint.sh //packages/<pkg>:all` |
| Format | `scripts/bazel-lint.sh --fix-format` |
| Run | `scripts/bazel-run.sh run //packages/<pkg>:<target>` |
