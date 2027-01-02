# 2027-01-02 — A device picker for deployment profiles (booted simulators, `adb` devices)

**Category:** Future enhancement
**Source:** `#remote-deploy` re-plan (closed PR #1748, deploy-targets); changeset `2027-01-02-remote-deploy-profile-store.md`

A deployment profile names its device as an input-schema field (for example `device: booted`), and the
operator types it in the profile editor. A picker that lists the host's booted iOS simulators and its `adb`
devices would make that easier. It would list them per host and offer them as an enum in the editor or at run
time.

**Why deferred:** the operator moved deployment profiles to the daemon on 2027-01-02. A profile on a host is now
both the opt-in and the capability that host announces, so the `deploy:` config block and `ListDeployTargets` of
#1748 have no consumer. Nothing in the streak needs a device listing.

**What exists to reuse:**
- `tddy-host-service`'s `ios_simulators::SimulatorLister`.
- #1748's contract: `packages/tddy-host-service/src/adb_devices.rs` has `parse_adb_devices` and an
  `AdbDeviceLister` port behind an `adb devices -l` command lister. It stays reachable through the closed PR's
  branch `feature/remote-deploy/deploy-targets`, head `9351dc58eb`.
