/**
 * Polls the daemon's `ProjectService.ListPendingWaits` for a project's pending waits — the
 * pending-waits indicator the Work queue pane mounts is fed from it.
 *
 * A wait is one `WaitSessionWatchEvents` stream an orchestrator holds open; it comes and goes as
 * the orchestrator's calls renew it, so the list is polled rather than streamed. The poll reaches
 * the daemon that holds the orchestrator, the way every other inspector panel reaches its daemon —
 * its `ProjectService` client.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
 */

import { useEffect, useState } from "react";
import type { Client } from "@connectrpc/connect";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import { rpcFailureText } from "tddy-client-web";
import type { PendingWaitView } from "tddy-workqueue-web";

/** How often the pending waits are re-listed: often enough that a wait started or cancelled
 * seconds ago is shown, rarely enough to stay off the daemon's back. */
const POLL_INTERVAL_MS = 5_000;

/** The project's pending waits, and why the poll is not delivering (`null` while it is). */
export interface PendingWaits {
  waits: PendingWaitView[];
  error: string | null;
}

/** One listed wait as the indicator shows it, from the daemon's proto. */
function waitViewOf(wait: Awaited<ReturnType<Client<typeof ProjectService>["listPendingWaits"]>>["waits"][number]): PendingWaitView {
  return {
    waitId: wait.waitId,
    ownerSessionId: wait.ownerSessionId,
    watchIds: [...wait.watchIds],
    sessionIds: [...wait.sessionIds],
    kinds: [...wait.kinds],
    startedAtUnixMs: Number(wait.startedAtUnixMs),
    deadlineUnixMs: Number(wait.deadlineUnixMs),
  };
}

/**
 * Lists `projectId`'s pending waits on `client` every few seconds. `waits` is empty until the
 * first listing arrives; a failed poll is reported in `error` and keeps the last listing. No
 * `client` means nothing to poll.
 */
export function usePendingWaits(
  client: Client<typeof ProjectService> | undefined,
  sessionToken: string,
  projectId: string,
): PendingWaits {
  const [waits, setWaits] = useState<PendingWaitView[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setWaits([]);
    setError(null);
    if (!client || !projectId) return;
    const abort = new AbortController();
    const list = async () => {
      try {
        const listed = await client.listPendingWaits(
          { sessionToken, projectId },
          { signal: abort.signal },
        );
        if (abort.signal.aborted) return;
        setError(null);
        setWaits(listed.waits.map(waitViewOf));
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

  return { waits, error };
}

/** Cancels one pending wait of the project on `client`, or says why it could not. */
export async function cancelPendingWait(
  client: Client<typeof ProjectService>,
  sessionToken: string,
  projectId: string,
  waitId: string,
): Promise<void> {
  await client.cancelPendingWait({ sessionToken, projectId, waitId });
}
