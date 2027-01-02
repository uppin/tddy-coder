# PRD: Each daemon owns its deployment profiles on disk

**Date:** 2027-01-02
**Type:** Feature
**Streak:** `#remote-deploy` — n2 of 8
**Product area:** daemon

## Affected features

- [Screen sharing sessions § iOS Simulator](../../web/screen-sharing-sessions.md)
- [Background tasks](../background-tasks.md)
- [Remote managed worktree](../remote-managed-worktree.md)
- [LiveKit peer discovery](../livekit-peer-discovery.md)

## Summary

A daemon keeps its deployment profiles as YAML files under its data directory, one per profile. A profile is a host-scoped action manifest: a runner (`script` or `service`), a command templated from its inputs, a target directory, an environment that stays on the host, a JSON Schema for the run's input and an optional JSON Schema for the output it reports once started. `HostService` lists, reads, writes and deletes them; a write is validated (schemas compile, every placeholder names an input, transfer keywords sit on string inputs). A file the operator edits by hand is read on the next list, and an invalid one is listed as invalid with the reason.

A **deployment profile** (decided 2027-01-02, modelled on makers-lt's `DeploymentProfile` and on tddy's own session-action manifest):

```yaml
# <tddy data dir>/deploy-profiles/<id>.yaml — one file per profile, owned by the daemon that runs it
id: ios-sim-dev-client            # [a-z0-9-]{1,64}, the file name
name: iOS simulator — Expo dev client
summary: Installs the .app on a booted simulator and opens the dev-client URL
runner: script                    # script (runs to exit) | service (long-running until stopped)
command: [sh, -c, "xcrun simctl install booted {{input.app}} && xcrun simctl openurl booted {{input.url}}"]
target_dir: ~/tddy-deploy/ios-sim # where transferred inputs land and the command runs
environment: {}                   # stays on this host; never shown to an agent
input_schema:                     # JSON Schema of the run's arguments
  type: object
  required: [app, url]
  properties:
    app: {type: string, x-tddy-transfer: directory}   # a session-side path, transferred into target_dir
    url: {type: string}
output_schema:                    # JSON Schema of what the runner reports once started (optional)
  type: object
  properties: {pid: {type: integer}}
```

## Background

The operator wants a session on one host (e.g. the Linux daemon mantas-udoo-ros) to deploy a custom-native Expo development build to a simulator or emulator on another host (the Mac), while Metro stays on the session's host; later the same machinery deploys server code to a directory on a host. Each daemon owns its deployment profiles — a command with a JSON Schema for its inputs and one for the output it reports on startup — and the operator assigns profiles from any connected host to a session. Every run is a tddy action and task, and the agent reads and queries those tasks' stdin/stdout/stderr/logs through tools. This node is one slice of that streak.

## Proposed changes

- New crate `tddy-deploy`: `:api` (the `DeployProfile` value, `Runner`, `ProfileIssue`, and the `ProfileStore` port) and a deep module (`FileProfileStore` over `<tddy data dir>/deploy-profiles/`, atomic writes, validation with `jsonschema` 0.26 — already in `Cargo.lock`). Its class goes in `tools/flat-dependencies/crates.json`.
- The schema keywords this streak reads later, validated here: `x-tddy-transfer: file|directory` (string inputs only; n5/n8 transfer them) and `x-tddy-route: true` (integer inputs only; n7 routes them).
- `HostService.ListDeployProfiles`, `GetDeployProfile`, `PutDeployProfile`, `DeleteDeployProfile` (`host.proto`), addressed by `daemon_instance_id`, served through `with_deploy_profiles(Arc<dyn ProfileStore>)`; `tddy-daemon` wires the file store.
- Listing for an agent is not this node's: `environment` values are returned to the operator's UI only.

**Staying the same:**

- No run, no transfer, no startup output handling (n5). The store only keeps `output_schema`.
- No UI (n3) and no assignment (n4).
- No agent tool: profiles are authored only by the operator, through the UI or the file on the host (orchestrator decision 2027-01-02).
- Device discovery (booted simulators, `adb devices`) is not here: a device is an input field. Recorded as a todo (closed #1748).

## Impact analysis

- **Users:** agents gain the capability above; nothing changes for sessions that do not use it.
- **Technical:** packages `tddy-deploy (new)`, `tddy-service-interface`, `tddy-host-service`, `tddy-daemon`, `tddy-client-web`, `tools/flat-dependencies`.
- **Security:** no new authority; scoped to the caller's own session or host config.

## Acceptance criteria

- [ ] a put profile is listed and read back unchanged
- [ ] profiles survive a new store over the same directory
- [ ] a profile file written by hand is listed on the next list
- [ ] an invalid profile file is listed as invalid with the reason
- [ ] an input schema that does not compile is refused naming the error
- [ ] an output schema that does not compile is refused
- [ ] a command placeholder naming no input is refused
- [ ] a transfer keyword on a non string input is refused
- [ ] a route keyword on a non integer input is refused
- [ ] an id outside the allowed characters is refused
- [ ] deleting a profile removes its file
- [ ] the host service puts lists gets and deletes a profile
- [ ] a refused profile answers the field and writes nothing

## Decisions

- **Re-plan** (operator, relayed by the orchestrator 2027-01-02): deployment profiles are defined and owned by each daemon and persisted on its filesystem, managed from a new menu item in the UI, declared with a JSON Schema for the input arguments and one for the output reported on startup, and assigned to a session by the operator in an inspector tab (and at creation); an orchestrator can assign them when it starts a session. This replaces the first pass-1 plan (agents created profiles on a target host after a cross-host approval).
- **Streak decomposition after the re-plan** (planner, accepted by the orchestrator 2027-01-02): 8 nodes — one stack `cross-host-approval` (n1 grants · n2 profile-store · n3 profiles-ui · n4 session-assignment · n5 deploy-run · n7 dev-server-route · n8 sftp-transfer) and one standalone node (n6 task-back-channel). A sweep node is reserved at the stack's tail. **Dropped:** deploy-targets (#1748 closed; device listing recorded as a todo), deploy-activation (assignment replaces it), deploy-capture (a device log is a `service` profile read through the task tools). **#1746 kept**, reshaped into n1 and rebuilt as docs + contract.
- **Profile model** (planner, accepted): makers-lt's host-side profile (`~/.maker-build/profiles/<name>.yaml`: `targetDir`, `environment`, `runner`) joined with tddy's session-action manifest (`command`, `input_schema`, `output_schema`). YAML under `<tddy data dir>/deploy-profiles/`; runners `script` and `service` (no systemd or docker yet); startup output is the JSON the runner writes to `$TDDY_DEPLOY_OUTPUT`, validated against `output_schema`; a `service` runner counts as started once it writes it. Schema keywords `x-tddy-transfer` (file or directory inputs moved into `target_dir`) and `x-tddy-route` (a session-host port proxied to the profile's host). Sources: makers-lt `maker-build/maker-build/src/deployment/deployer.ts:12`, `deploy.ts:164`, `docs/ft/maker-build/remote-deployment.md`; tddy `packages/tddy-actions/api/convert.rs:14`, `packages/tddy-actions/src/pipeline.rs:135`.
- **Authoring** (orchestrator, 2027-01-02): profiles are authored only by the operator, in the UI or in the file on the host. Agents list and run the profiles assigned to their session, never author them, and never see a profile's `environment`.
- **Approval** (operator, 2027-01-02): no prompt on the profile's host. An orchestrator that assigns profiles asks the operator first with an elicitation in its own session, driven by its system-prompt guidance. The profile's host enforces grants: a run is refused unless a grant covers the session and the profile. StartSession does not refuse an orchestrator assignment without a recorded approval (see n5).
- **Mid-session changes** (orchestrator, 2027-01-02): assignments can change from the inspector tab; unassigning revokes the grant and stops that session's tasks for the profile.
- **#flat-t4 gate** (orchestrator, 2027-01-02): every node with an agent tool or a session-start change (n5, n6, n7, n8) is designed against the post-#1743 shape and cut only after #1738, #1747 (85c-1) and #1743 merge. n1–n4 add no agent tool and stay off the session-start path, so they start now. **Rejected alternative:** cut every node now and rebase across #flat-t4 later — the tools would add `tddy-daemon-rpc` → `tddy-tool-engine` code and guard rows that #1743 removes.
- **Transfer** (D10, accepted): a chunked staging forward behind an `ArtifactTransfer` port first (n5); SFTP replaces it at the stack's tail (n8), whose contract is written last while D1 (the server library) is with the operator.
- **Verification** (orchestrator, operator rule): no local Bazel builds on the Mac; contracts are verified on CI (`#forcebuild` once per draft, a CI slot asked first); `[G]`/`[W]`/`[F]` run on the Linux host remote-loop.
- **No `1-OVERVIEW.md` edit**: `docs/ft/daemon/` has no overview file; the PRD is linked from the changeset, and the wrap moves it into the feature doc.
