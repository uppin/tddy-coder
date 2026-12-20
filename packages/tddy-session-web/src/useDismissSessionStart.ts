/**
 * Dismissing a failed or cancelled start (`#start-tab` 4/8): `DismissSessionStart` on the host that
 * ran it — the one its row names — never on the selected host. Removing the row is the caller's,
 * once the host has said yes.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import type { SessionStart } from "./sessionStarts";

/** What a dismiss came to: gone on its host, or refused with the host's reason. */
export type DismissOutcome = { dismissed: true } | { dismissed: false; reason: string };

/** Returns a function that dismisses a start on the host that ran it. */
export function useDismissSessionStart(sessionToken: string): (start: SessionStart) => Promise<DismissOutcome> {
  // TODO(start-rows): implement — `useDaemonClientFor(SessionService, start.daemonInstanceId)`.
  void sessionToken;
  return async () => ({ dismissed: false, reason: "not implemented" });
}
