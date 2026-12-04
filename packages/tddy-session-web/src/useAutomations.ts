/**
 * Polls the daemon's `ProjectService.ListProjectAutomations` for a project's automations — the Work
 * queue pane's Automations section is fed from it (`#automations` 4/4). Polled on the pending
 * waits' cadence: an automation's run state changes as it runs, and nothing streams it.
 *
 * Changeset: docs/dev/1-WIP/2026-12-02-automations-web-list.md
 */

import { useEffect, useState } from "react";
import type { Client } from "@connectrpc/connect";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import { rpcFailureText } from "tddy-client-web";
import type { AutomationView } from "tddy-workqueue-web";

/** How often the automations are re-listed: the pending waits' cadence. */
const POLL_INTERVAL_MS = 5_000;

/** The project's automations, and why the poll is not delivering (`null` while it is). */
export interface Automations {
  automations: AutomationView[];
  error: string | null;
}

/** One listed automation as the section shows it, from the daemon's proto. */
function automationViewOf(
  automation: Awaited<
    ReturnType<Client<typeof ProjectService>["listProjectAutomations"]>
  >["automations"][number],
): AutomationView {
  return {
    automationId: automation.automationId,
    name: automation.name,
    enabled: automation.enabled,
    triggerSummary: automation.triggerSummary,
    actionSummary: automation.actionSummary,
    targetSessionId: automation.targetSessionId,
    createdBySessionId: automation.createdBySessionId,
    nextRunAtUnixMs:
      automation.nextRunAtUnixMs === undefined ? null : Number(automation.nextRunAtUnixMs),
    lastRun:
      automation.lastRun === undefined
        ? null
        : {
            atUnixMs: Number(automation.lastRun.atUnixMs),
            outcome: automation.lastRun.outcome,
            detail: automation.lastRun.detail,
          },
    pending:
      automation.pending === undefined
        ? null
        : {
            sinceUnixMs: Number(automation.pending.sinceUnixMs),
            waitingForSessionId: automation.pending.waitingForSessionId,
          },
  };
}

/**
 * Lists `projectId`'s automations on `client` every few seconds. `automations` is empty until the
 * first listing arrives; a failed poll is reported in `error` and keeps the last listing. No
 * `client` means nothing to poll.
 */
export function useAutomations(
  client: Client<typeof ProjectService> | undefined,
  sessionToken: string,
  projectId: string,
): Automations {
  const [automations, setAutomations] = useState<AutomationView[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setAutomations([]);
    setError(null);
    if (!client || !projectId) return;
    const abort = new AbortController();
    const list = async () => {
      try {
        const listed = await client.listProjectAutomations(
          { sessionToken, projectId },
          { signal: abort.signal },
        );
        if (abort.signal.aborted) return;
        setError(null);
        setAutomations(listed.automations.map(automationViewOf));
      } catch (err) {
        // An abort on unmount is not a failure; anything else keeps the last listing and is shown.
        if (!abort.signal.aborted) setError(rpcFailureText(err));
      }
    };
    void list();
    const poll = setInterval(list, POLL_INTERVAL_MS);
    return () => {
      abort.abort();
      clearInterval(poll);
    };
  }, [client, sessionToken, projectId]);

  return { automations, error };
}
