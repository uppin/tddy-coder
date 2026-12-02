/**
 * Polls the daemon's `ProjectService.ListProjectAutomations` for a project's automations — the Work
 * queue pane's Automations section is fed from it (`#automations` 4/4). Polled on the pending
 * waits' cadence: an automation's run state changes as it runs, and nothing streams it.
 *
 * Changeset: docs/dev/1-WIP/2026-12-02-automations-web-list.md
 */

import type { Client } from "@connectrpc/connect";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import type { AutomationView } from "tddy-workqueue-web";

/** The project's automations, and why the poll is not delivering (`null` while it is). */
export interface Automations {
  automations: AutomationView[];
  error: string | null;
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
  void client;
  void sessionToken;
  void projectId;
  // TODO(web-list): implement
  return { automations: [], error: null };
}
