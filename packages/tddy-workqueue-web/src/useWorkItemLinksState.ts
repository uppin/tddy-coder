import { useEffect, useState } from "react";
import type { Client } from "@connectrpc/connect";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import type { WorkQueueService, WorkQueueAddress } from "tddy-client-web/gen/work_queue_pb";
import type { ItemChecks, LinkableSession, WorkItemLinks } from "./workItemLinks";
import { groupRollupView, type GroupRollupViewModel } from "./groupRollup";
import type { ItemChainHealth } from "./WorkItemChainHealth";
import { toScheduleViewModel, type ScheduleViewModel } from "./SchedulesPanel";

type Address = Pick<WorkQueueAddress, "projectId" | "queueId" | "daemonInstanceId">;

export interface UseWorkItemLinksStateArgs {
  workQueueClient?: Client<typeof WorkQueueService>;
  /** `WorkQueueService` on the host that holds the queue — its `StreamWorkQueueStatus` is served only there. */
  statusClient: Client<typeof WorkQueueService> | null;
  sessionToken: string;
  address: Address;
  sessions: SessionEntry[];
  /** Applies the queue a link call answers with — every link call answers the queue after the change. */
  onWorkQueueJson: (workQueueJson: string) => void;
  /** Receives each item's leaks and line state (`#workqueue` 12/14), which ride on the same stream. */
  onChainHealth?: (health: ReadonlyMap<string, ItemChainHealth>) => void;
  /** Receives the armed merges and propagations (`#workqueue` 13/14), re-evaluated on every update. */
  onSchedules?: (schedules: ScheduleViewModel[]) => void;
  /** Receives the number of waves the daemon derives (`#workqueue` 14/14) — the Land range's upper bound. */
  onWaveCount?: (waveCount: number) => void;
}

function failureReason(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

function withoutItem(errors: Record<string, string>, itemId: string): Record<string, string> {
  if (!(itemId in errors)) return errors;
  const next = { ...errors };
  delete next[itemId];
  return next;
}

/**
 * The queue view's [`WorkItemLinks`](./workItemLinks) (`#workqueue` 6/14): the four link calls with
 * their per-item refusals, and each PR'ed item's live check counts from `StreamWorkQueueStatus` on the
 * host that holds the queue — it pushes a snapshot, then one per GitHub inbox change or queue change;
 * the browser never polls.
 * `null` without a client, so the rows offer no link controls.
 */
export function useWorkItemLinksState({
  workQueueClient,
  statusClient,
  sessionToken,
  address,
  sessions,
  onWorkQueueJson,
  onChainHealth,
  onSchedules,
  onWaveCount,
}: UseWorkItemLinksStateArgs): WorkItemLinks | null {
  const [errorByItemId, setErrorByItemId] = useState<Record<string, string>>({});
  const [checksByItemId, setChecksByItemId] = useState<Readonly<Record<string, ItemChecks>>>({});
  const [rollupByItemId, setRollupByItemId] = useState<Readonly<Record<string, GroupRollupViewModel>>>({});

  useEffect(() => {
    if (!statusClient?.streamWorkQueueStatus) return;
    const abort = new AbortController();
    (async () => {
      try {
        for await (const view of statusClient.streamWorkQueueStatus(
          { sessionToken, queue: address },
          { signal: abort.signal },
        )) {
          const next: Record<string, ItemChecks> = {};
          const rollups: Record<string, GroupRollupViewModel> = {};
          const health = new Map<string, ItemChainHealth>();
          for (const item of view.items) {
            if (item.group) {
              rollups[item.itemId] = groupRollupView(item.group);
            }
            if (item.line) {
              health.set(item.itemId, {
                leaks: item.leaks.map((leak) => ({ sha: leak.sha, ancestor: leak.ancestor })),
                line: {
                  state: item.line.state as "linear" | "behind" | "conflicting" | "unknown",
                  by: item.line.by,
                },
              });
            }
            if (item.hasChecks) {
              next[item.itemId] = {
                running: item.checksRunning,
                failed: item.checksFailed,
                succeeded: item.checksSucceeded,
                runs: item.checks,
              };
            }
          }
          setChecksByItemId(next);
          setRollupByItemId(rollups);
          onChainHealth?.(health);
          onSchedules?.(view.schedules.map(toScheduleViewModel));
          onWaveCount?.(view.items.reduce((most, item) => Math.max(most, item.wave), 0));
        }
      } catch {
        // Keep the counts shown; a dropped stream must not blank them.
      }
    })();
    return () => abort.abort();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [statusClient, sessionToken, address.projectId, address.queueId, address.daemonInstanceId]);

  if (!workQueueClient) return null;

  const runLinkCall = async (itemId: string, call: () => Promise<{ workQueueJson: string }>) => {
    setErrorByItemId((prev) => withoutItem(prev, itemId));
    try {
      const res = await call();
      onWorkQueueJson(res.workQueueJson);
    } catch (err) {
      setErrorByItemId((errors) => ({ ...errors, [itemId]: failureReason(err) }));
    }
  };

  return {
    sessions: sessions.map(
      (entry): LinkableSession => ({
        sessionId: entry.sessionId,
        label: entry.displayName || entry.sessionId,
        daemonInstanceId: entry.daemonInstanceId,
      }),
    ),
    checksByItemId,
    rollupByItemId,
    errorByItemId,
    onAssignPr: (itemId, pullNumber) =>
      void runLinkCall(itemId, () =>
        workQueueClient.assignWorkItemPr({
          sessionToken,
          queue: address,
          itemId,
          pullNumber: BigInt(pullNumber),
        }),
      ),
    onUnassignPr: (itemId) =>
      void runLinkCall(itemId, () => workQueueClient.unassignWorkItemPr({ sessionToken, queue: address, itemId })),
    onLinkSession: (itemId, session) =>
      void runLinkCall(itemId, () =>
        workQueueClient.linkWorkItemSession({
          sessionToken,
          queue: address,
          itemId,
          sessionId: session.sessionId,
          daemonInstanceId: session.daemonInstanceId,
        }),
      ),
    onUnlinkSession: (itemId, sessionId) =>
      void runLinkCall(itemId, () =>
        workQueueClient.unlinkWorkItemSession({ sessionToken, queue: address, itemId, sessionId }),
      ),
    onSetLabels: (itemId, labels) =>
      void runLinkCall(itemId, () =>
        workQueueClient.setWorkItemLabels({ sessionToken, queue: address, itemId, labels }),
      ),
    onClearBadge: (itemId, key) =>
      void runLinkCall(itemId, () =>
        workQueueClient.clearWorkItemBadge({ sessionToken, queue: address, itemId, key }),
      ),
    onAnswerQuestion: (itemId, optionId) =>
      void runLinkCall(itemId, async () => {
        const answered = await workQueueClient.answerWorkItemQuestion({
          sessionToken,
          queue: address,
          itemId,
          optionId,
        });
        // A decision that did not reach the PR body is kept and retried; the operator is told why.
        if (!answered.mirrored && answered.mirrorError) {
          onWorkQueueJson(answered.workQueueJson);
          throw new Error(`Recorded, but not yet on the pull request: ${answered.mirrorError}`);
        }
        return answered;
      }),
  };
}
