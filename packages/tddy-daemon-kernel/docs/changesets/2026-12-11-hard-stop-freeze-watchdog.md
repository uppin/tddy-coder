# 2026-12-11 — `freeze_watchdog.{enabled, quiet_minutes}` daemon config

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)

`config::freeze_watchdog` (new): `FreezeWatchdogConfig { enabled: bool = true,
quiet_minutes: u64 = 50 }` with `quiet()` (`Duration::from_secs(quiet_minutes *
60)`) and `FREEZE_WATCHDOG_TICK` (60 s), wired as `#[serde(default)]
DaemonConfig::freeze_watchdog` so absent config means on-at-50-minutes. Two unit
tests: defaults on and 50, and the off switch.
