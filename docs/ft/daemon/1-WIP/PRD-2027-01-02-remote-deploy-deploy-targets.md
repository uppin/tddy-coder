# PRD: Hosts announce what they can be deployed to

**Date:** 2027-01-02
**Type:** Feature
**Streak:** `#remote-deploy` — n2 of 9
**Product area:** daemon

## Affected features

- [Screen sharing sessions § iOS Simulator](../../web/screen-sharing-sessions.md)
- [Background tasks](../background-tasks.md)
- [Remote managed worktree](../remote-managed-worktree.md)
- [LiveKit peer discovery](../livekit-peer-discovery.md)

## Summary

A host declares, in an opt-in `deploy:` block of its config, which deployment target kinds it offers (`ios_simulator`, `android_emulator`). `HostService.ListDeployTargets` lists the concrete targets of each enabled kind — booted simulators, `adb` devices — and the common-room advertisement carries the enabled kinds so a host picker can filter without a call.

## Background

The operator wants a session on one host (e.g. the Linux daemon mantas-udoo-ros) to deploy a custom-native Expo development build to a simulator or emulator on another host (the Mac), while Metro stays on the session's host; later the same machinery deploys server code to a directory on a host. Every cross-host setup is approved by the operator in the UI, every deployment runs as a tddy action and task, and the agent reads and queries those tasks' stdin/stdout/stderr/logs through tools. This node is one slice of that streak.

## Proposed changes

- `deploy:` in the daemon config (`tddy-daemon-kernel` config): `ios_simulator: bool`, `android_emulator: bool`, both default `false`. An absent block offers nothing.
- `HostService.ListDeployTargets` (`host.proto`): per enabled kind, the targets (`kind`, `target_id`, `label`, `state`) or the kind marked unavailable with a reason (no `xcrun`, no `adb`). Addressed by `daemon_instance_id` like `GetHostTooling`.
- A new module `tddy-host-service/src/deploy_targets.rs`: reuses `ios_simulators::SimulatorLister`, plus a new `adb_devices.rs` lister that runs `adb devices -l`.
- `DaemonAdvertisement.deploy_kinds` (`tddy-daemon-livekit`), filled from config only.

**Staying the same:**

- No agent tool. `ListDeployTargets` as a tool is n4's, because tools wait on #flat-t4.
- No profiles, no approval, no device state beyond the listing.
- `directory` targets (future server-code deploys) are not parsed yet.
- Does not grow `host_tooling.rs`: code issue, not claimed.

## Impact analysis

- **Users:** agents gain the capability above; nothing changes for sessions that do not use it.
- **Technical:** packages `tddy-daemon-kernel`, `tddy-host-service`, `tddy-service-interface`, `tddy-daemon-livekit`, `tddy-daemon`.
- **Security:** no new authority; scoped to the caller's own session or host config.

## Acceptance criteria

- [ ] a host with no deploy block offers no target
- [ ] an enabled ios simulator kind lists each booted simulator as a target
- [ ] an enabled android kind lists each adb device by serial and model
- [ ] a kind whose tool is missing is listed unavailable with the reason
- [ ] a disabled kind is not listed even when its devices exist
- [ ] parse adb devices reads serial state and model
- [ ] the advertisement carries the enabled deploy kinds
- [ ] an advertisement without deploy kinds parses as none
- [ ] a deploy block parses and every kind defaults off

## Decisions

- **Streak decomposition** (planner, confirmed by the orchestrator 2027-01-02): 9 nodes — one stack `cross-host-approval` (n1 · n2 · n4 · n5 · n6 · n7 · n8 · n9) and one standalone node (n3). Source: `plans/remote-expo-simulator-investigation.md` Part 3 on branch `investigate/remote-expo-simulator`. A sweep node is reserved at the stack's tail.
- **Interview answers taken as recommended** (non-blocking): approval for cross-host actions only (D2); default grant scope *this project* (D3); iOS binary built by hand on the Mac for now (D4); capabilities opt-in (D5); profiles stored on the target host (D6); deploy pipeline as a built-in daemon action kind (D7); activation argv through `render_argv` (D8); task tools for every session (D9); a chunked staging transfer first, SFTP replacing it at the stack's tail (D10 — so the SFTP contract can be written last while D1 is with the operator).
- **#flat-t4 gate** (orchestrator, 2027-01-02): every node with an agent tool (n3, n4–n9) is designed against the post-#1743 shape and cut only after #1738, 85c-1 and #1743 merge; n6 also waits for #1728; n1 and n2 start now, a rebase over #1740 accepted. **Rejected alternative:** cut every node now and rebase across #flat-t4 later — the streak's tools would add `tddy-daemon-rpc` → `tddy-tool-engine` code and guard rows that #1743 removes, and each tool node would carry a large conflict surface through the chain.
- **Verification** (orchestrator, operator rule): no local Bazel builds on the Mac; contracts are verified on CI (`#forcebuild` once per draft, a CI slot asked first); `[G]`/`[W]`/`[F]` run on the Linux host remote-loop.
- **Stack order n1 before n2** (orchestrator): both wave 1 with the same dependents; n1 (approval) first because neither node's pass 2 waits, and approval is the more general surface.
- **No `1-OVERVIEW.md` edit**: `docs/ft/daemon/` has no overview file; the PRD is linked from the changeset, and the wrap moves it into the feature doc.
