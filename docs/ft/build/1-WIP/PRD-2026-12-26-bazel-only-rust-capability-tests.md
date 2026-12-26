# Run the tests that need tmux, ssh, ripgrep, host root or cgroups under Bazel in CI - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

The runner takes the capabilities a host offers and runs those sets after the hermetic run; a capability not named stays build-only. The CI job offers `host-tools`, `host-root` and `cgroups`. A host tool that is missing fails before Bazel starts.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 35 non-hermetic targets are built and never run in CI, and 37 more files that need the same host capabilities are left out of Bazel altogether. Only cargo runs them today, so the cargo test jobs cannot go until Bazel does.

## Proposed Changes

### What's Changing

- `scripts/bazel-acceptance.sh --capabilities <tag,…>`: runs those `nonhermetic-test` sets, each with its `--config`
- per-file capability tags: `tddy_rust_crate(nonhermetic_tests = {"tests/x.rs": "host-tools"})`
- `scripts/bazel-capabilities.sh`: the preflight that names a missing host tool
- the host setup of the `Bazel` job (tmux, openssh, ripgrep, unprivileged user namespaces)

### What's Staying the Same

- the `livekit` tag and its server (livekit-tests)
- the `qemu` tag (vm-tests)
- suites that only lack rust-analyzer or a data file (rust-analyzer-tests, excluded-tests)

## Impact Analysis

### Technical Impact

Today: `nonhermetic_tag` is one string per crate, `nonhermetic_tests` a list. The runner builds these targets and prints how to run them. CI's user namespaces are restricted, so jail suites skip themselves there.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement `--capabilities` in `scripts/bazel-acceptance.sh` and the preflight in `scripts/bazel-capabilities.sh`.
2. Let `nonhermetic_tests` take a dict of file → tag; keep the list form meaning `nonhermetic_tag`.
3. Port the tmux files (tddy-cli-sessions, tddy-agent-launch, tddy-worktree-service), then the ssh and sshd files, then the ripgrep ones, one crate per commit; run each file once before tagging it.
4. Port `tddy-supervisor`'s nine files as `host-root` or `cgroups`.
5. Port `tddy-daemon-sandbox`'s five files and the four macOS seatbelt files; shorten the socket path the jail test uses.
6. Install the tools and set `kernel.apparmor_restrict_unprivileged_userns=0` in the job, then pass `--capabilities host-tools,host-root,cgroups`.
7. Fix what the jail suites report the first time they really run; update or delete each per-crate TODO file.

## Acceptance Criteria

- [ ] CI runs every `host-tools`, `host-root` and `cgroups` target and reports a failure in any of them
- [ ] no acceptance list excludes a file for want of tmux, ssh, sshd, ripgrep or the supervisor binary

## References

- Changeset: [2026-12-26-bazel-only-rust-capability-tests.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-capability-tests.md)
