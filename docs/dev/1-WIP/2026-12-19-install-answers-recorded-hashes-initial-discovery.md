# Initial discovery: InstallHostLaunchScripts answers the installed hashes it recorded

**Changeset:** [2026-12-19-install-answers-recorded-hashes.md](./2026-12-19-install-answers-recorded-hashes.md)

## Combined conclusions

- `HostRoster::install_launch_scripts` (`packages/tddy-host-roster/src/roster.rs:364-388`) runs
  `crate::install::install_launch_scripts`, records each installed script's `sha256` in the store
  through `RosterStore::record_installed_launch_script`, then returns `outcome.installed`.
- `outcome.installed` is `set.scripts.clone()` (`packages/tddy-host-roster/src/install.rs:47`) — the
  set read **before** the install, so every returned script still carries the pre-install
  `installed_sha256` (`None` on a first install, a stale hash on a re-install). The store is right;
  the answer is not.
- The tool layer (`packages/tddy-daemon-rpc/src/exec_tool/host_tools.rs:379-394`) renders that
  answer through `script_json`, so `InstallHostLaunchScripts` answers `installed: false`,
  `installed_sha256: null` while `GetHostLaunchScripts` (which reads the store) answers
  `installed: true`. Observed 2026-12-18 on the Coder workspace remote-big.
- The single source of truth for the installed hash is the store; `RosterStore::launch_scripts`
  (`store.rs:107`) reads the host's set back.
- Existing tests miss it: the roster acceptance test
  (`tests/host_launch_install_roster_acceptance.rs:49`) asserts the store via
  `launch_script_set`, and the tool test (`packages/tddy-daemon-rpc/tests/host_tools_acceptance.rs:631`)
  asserts the installed answer's **length** and then the `GetHostLaunchScripts` answer — neither
  inspects the install's own answer.
- `roster.rs` is 518 production lines, already over the 500 budget and recorded as
  `packages/tddy-host-roster/docs/code-issues/oversized-file-roster.md` (unclaimed). The fix must
  keep growth to a line or two; the split stays deferred.

## Exploration 1

Sequence: grep for `install_launch_scripts|record_installed_launch_script|outcome.installed` in
`packages/tddy-host-roster/src`; read `install.rs` (whole), `roster.rs:340-400`, `store.rs:100-180`,
`model.rs` (`installed_sha256`, `is_installed` at :55-61); `wc -l` over `src/`; listed
`tests/` and `docs/code-issues/`; read `tests/host_launch_install_roster_acceptance.rs` and
`docs/code-issues/oversized-file-roster.md`; grep `fn script_json` → `host_tools.rs:453`; read
`host_tools.rs:375-470` and `host_tools_acceptance.rs:625-700`; scanned `docs/dev/todo/` for
`launch.script|install_launch|host-launch` (one hit,
`2026-12-14-ci-did-not-run-start-session-args-parity.md` — CI coverage of a different suite,
unrelated).

Excerpt — `roster.rs:378-387`:

```rust
let outcome = crate::install::install_launch_scripts(&*shell, &set).await?;
for script in &outcome.installed {
    self.deps.store.record_installed_launch_script(
        &resolved.dir, host_id, &script.name, &script.sha256,
    )?;
}
Ok((outcome.installed, outcome.probe_output))
```

Excerpt — `install.rs:45-48`:

```rust
Ok(LaunchInstallOutcome {
    installed: set.scripts.clone(),
    probe_output,
})
```
