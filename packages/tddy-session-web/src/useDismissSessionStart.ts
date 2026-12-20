/**
 * Dismissing a failed or cancelled start (`#start-tab` 4/8): `DismissSessionStart` on the host that
 * ran it — the one its row names — never on the selected host. Removing the row is the caller's,
 * once the host has said yes.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import { useCallback } from "react";
import { hostNotConnectedText, rpcFailureText, useHostConnector, useHostLabel } from "tddy-client-web";
import { SessionService } from "tddy-client-web/gen/session_pb";
import type { SessionStart } from "./sessionStarts";

/** What a dismiss came to: gone on its host, or refused with the host's reason. */
export type DismissOutcome = { dismissed: true } | { dismissed: false; reason: string };

/** Returns a function that dismisses a start on the host that ran it. */
export function useDismissSessionStart(sessionToken: string): (start: SessionStart) => Promise<DismissOutcome> {
  const connectHost = useHostConnector();
  const hostLabel = useHostLabel();
  return useCallback(
    async (start: SessionStart): Promise<DismissOutcome> => {
      const client = connectHost(start.daemonInstanceId)?.clientFor(SessionService) ?? null;
      if (!client) {
        return { dismissed: false, reason: hostNotConnectedText(hostLabel(start.daemonInstanceId)) };
      }
      try {
        await client.dismissSessionStart({ sessionToken, taskId: start.taskId });
        return { dismissed: true };
      } catch (err) {
        return { dismissed: false, reason: rpcFailureText(err) };
      }
    },
    [connectHost, hostLabel, sessionToken],
  );
}
