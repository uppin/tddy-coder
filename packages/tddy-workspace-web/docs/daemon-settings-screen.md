# Daemon settings screen — integration status lines

Feature doc: [Daemon settings § On the settings screen](../../../docs/ft/daemon/daemon-settings.md#on-the-settings-screen).

## Debug tools

The **Debug tools** section
(`data-testid="daemon-settings-debug-tools"`,
[app debug tools](../../../docs/ft/coder/app-debug-tools.md)) renders only when the daemon reports
eligible projects — `GetConfigResponse.app_debug_tools.eligible_projects` names them under
`daemon-settings-debug-tools-eligible-projects`, and on any other daemon there is nothing here to
configure. Inside it:

| Piece | Role |
|---|---|
| the toggle (`daemon-settings-debug-tools-enabled`) | the master switch, saved as the `app_debug_tools.enabled` field of `UpdateConfig` through `settingsForm` |
| the URL list (`daemon-settings-debug-tools-url-list`, one `daemon-settings-debug-tools-url` per entry) | shown while the toggle is on; off hides the list but keeps it in the config file, so switching back on is the toggle alone |
| the URL field (`daemon-settings-debug-tools-new-url`) and **Add URL** (`daemon-settings-debug-tools-add-url`) | append a project URL to the saved list |
| `DebugToolsAudit` (`daemon-settings-debug-tools-audit`, one `daemon-settings-debug-tools-audit-entry` per entry) | the latest audit entries of the app debug tools — who, what, which window and the outcome — read through `AppDebugService.ListAuditEntries` on mount and refreshed after every successful save |

A refused save (an agent's token, or turning the tools on with no matching project) surfaces in the
screen's save error slot (`daemon-settings-error`) like any other.

## Integration status lines

`src/settings/DaemonSettingsScreen.tsx` renders two status lines from
`DaemonConfigService.GetIntegrationStatus`: the LiveKit block's
(`data-testid="daemon-settings-livekit-status"`, from the `livekit` entry) and a **Telegram** block
(`data-testid="daemon-settings-telegram-status"`, from the `telegram` entry). The Telegram block has
no fields — Telegram is configured in the YAML file — and is not rendered at all when the daemon
reports no `telegram` entry.

| Piece | Role |
|---|---|
| `integrationStatusText.ts` | Pure: `(IntegrationStatus, now) → "Off" \| "Missing: …" \| "Connecting…" \| "Connected · 3m" \| "Unreachable · 12s: <error>"`. Seconds under a minute, minutes under an hour, then hours; a clock-skewed `since` clamps to `0s`. An unknown state throws rather than guessing a label. Integration-agnostic: both lines use it |
| `readIntegrationStatus` (in the screen) | One read, which sets both lines from the same answer. `Unimplemented` hides both lines and sets a ref that stops every later read for this mount; any other error becomes `Status unavailable: <message>` on the LiveKit line and drops the Telegram line (whether the daemon has a Telegram entry is then unknown) — never the save error |
| Polling | On mount, every `INTEGRATION_STATUS_POLL_MS` (5 s) until unmount, and once after a successful save |

## Tests

- `integrationStatusText.test.ts` (bun) — one case per state plus the duration units.
- `cypress/component/DaemonSettingsDebugTools.cy.tsx` — the Debug tools section: absent when the
  daemon reports no eligible project, the toggle revealing the seeded list, edits saved, and the
  list hidden again on off.
- `cypress/component/DaemonSettingsIntegrationStatus.cy.tsx` — each LiveKit state, refresh after
  save, `Unimplemented` (no line, form works), a failing read; Telegram's state beside LiveKit's, a
  misconfigured Telegram's missing token, no Telegram line without a `telegram` entry, and the
  Telegram line dropped when a later read fails. The driver's `aDaemonReportingIntegrations(...)`
  answers each read with the next entry, `aDaemonReportingAllOf(...)` reports several entries on
  every read, and `aDaemonReportingOnceThenFailing(...)` fails every read after the first (the last
  two share `anIntegrationStatusAnswer`). All three mint `since` at answer time, so no case depends on how long a mount
  takes. `aTelegramIntegration(...)` builds the `telegram` entry.
