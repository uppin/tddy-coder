import { useState } from "react";
import type { Client } from "@connectrpc/connect";
import type { BranchResolution, WorkQueueService, WorkQueueAddress as WireWorkQueueAddress } from "tddy-client-web/gen/work_queue_pb";
import type { WorkItem } from "./workQueue";
import { baseSyncView, canPullFromBase } from "./baseSyncStatus";
import type { DirtyWorktreePrompt } from "./DirtyWorktreeDialog";
import { resolveRepointTarget } from "./startBlockers";
import {
  failureReason,
  unpushedPullReason,
  withoutNode,
  withoutNodeInFlight,
} from "./workItemMutationState";

/** The fields of a `work_queue.WorkQueueAddress` the mutations act on — the view's own type. */
type QueueAddress = Pick<WireWorkQueueAddress, "projectId" | "queueId" | "daemonInstanceId">;

export interface UseWorkQueueMutationsArgs {
  /** `work_queue.WorkQueueService` — every planned-PR control below is one of its calls. */
  workQueueClient?: Client<typeof WorkQueueService>;
  sessionToken: string;
  address: QueueAddress;
  /** The queue's items — repoint and pull read the node they act on out of it. */
  nodes: WorkItem[];
  /** One-call branch resolution per branch — the repoint target and the pull comparison read it. */
  branchResolutionByBranch: Record<string, BranchResolution>;
  /** The project's default branch; the repoint target falls back to it (D20). */
  defaultBranch: string;
  /** Records the resolution a pull's answer carries, so the row repaints at once. */
  setResolution: (branch: string, resolution: BranchResolution) => void;
  /** Applies the queue every mutation's answer carries — the newest copy wins. */
  applyWorkQueueJson: (workQueueJson: string) => void;
}

/**
 * The stack view's row mutations (`#workqueue` 6/14, 7/14, 12/14): repoint, reorder, pull from the
 * base, and the explicit lifecycle status.
 *
 * One hook rather than inline handlers: each mutation guards the same shared in-flight set (a repoint
 * and a pull rewrite the same branch's refs; a reorder runs one step at a time through the same
 * in-flight gate), reports its refusal on the row it acted on, and offers the queue its answer
 * carries. A dirty worktree is not destroyed silently: the pull is parked in the returned
 * `dirtyWorktreePrompt` until the dialog commits it or the operator cancels.
 */
export function useWorkQueueMutations({
  workQueueClient,
  sessionToken,
  address,
  nodes,
  branchResolutionByBranch,
  defaultBranch,
  setResolution,
  applyWorkQueueJson,
}: UseWorkQueueMutationsArgs) {
  const [repointErrorByNodeId, setRepointErrorByNodeId] = useState<Record<string, string>>({});
  const [branchMutatingNodeIds, setBranchMutatingNodeIds] = useState<ReadonlySet<string>>(new Set());
  const [reorderErrorByNodeId, setReorderErrorByNodeId] = useState<Record<string, string>>({});
  const [reorderingNodeIds, setReorderingNodeIds] = useState<ReadonlySet<string>>(new Set());
  const [syncErrorByNodeId, setSyncErrorByNodeId] = useState<Record<string, string>>({});
  const [statusErrorByNodeId, setStatusErrorByNodeId] = useState<Record<string, string>>({});
  const [dirtyWorktreePrompt, setDirtyWorktreePrompt] = useState<DirtyWorktreePrompt | null>(null);

  const handleRepoint = async (itemId: string) => {
    if (!workQueueClient) return;
    const node = nodes.find((n) => n.itemId === itemId);
    if (!node) return;
    if (branchMutatingNodeIds.has(itemId)) return;
    setBranchMutatingNodeIds((prev) => new Set(prev).add(itemId));
    setRepointErrorByNodeId((prev) => withoutNode(prev, itemId));
    try {
      const res = await workQueueClient.repointWorkItem({
        sessionToken,
        stack: address,
        itemId,
        targetBaseBranch: resolveRepointTarget(node, nodes, branchResolutionByBranch, defaultBranch),
      });
      applyWorkQueueJson(res.workQueueJson);
    } catch (err) {
      setRepointErrorByNodeId((errors) => ({ ...errors, [itemId]: failureReason(err) }));
    } finally {
      setBranchMutatingNodeIds((prev) => withoutNodeInFlight(prev, itemId));
    }
  };

  const handleReorder = async (itemId: string, direction: "up" | "down") => {
    if (!workQueueClient) return;
    if (reorderingNodeIds.has(itemId)) return;
    setReorderingNodeIds((prev) => new Set(prev).add(itemId));
    setReorderErrorByNodeId((prev) => withoutNode(prev, itemId));
    try {
      const res = await workQueueClient.reorderWorkItem({
        sessionToken,
        stack: address,
        itemId,
        direction,
      });
      applyWorkQueueJson(res.workQueueJson);
    } catch (err) {
      setReorderErrorByNodeId((errors) => ({ ...errors, [itemId]: failureReason(err) }));
    } finally {
      setReorderingNodeIds((prev) => withoutNodeInFlight(prev, itemId));
    }
  };

  // A drop `delta` rows away is that many one-step `ReorderWorkItem`s: the same `display_order` the arrows write.
  const handleMove = async (itemId: string, delta: number) => {
    for (let step = 0; step < Math.abs(delta); step += 1) {
      await handleReorder(itemId, delta < 0 ? "up" : "down");
    }
  };

  // An explicit lifecycle status on one item, or `derived` to clear one. The daemon's answer is the
  // queue after the change; a refusal is shown on the row, which keeps its previous status.
  const handleSetStatus = async (itemId: string, kind: string, note?: string) => {
    if (!workQueueClient) return;
    setStatusErrorByNodeId((prev) => withoutNode(prev, itemId));
    try {
      const res = await workQueueClient.setWorkItemStatus({
        sessionToken,
        queue: address,
        itemId,
        kind,
        note: note ?? "",
      });
      applyWorkQueueJson(res.workQueueJson);
    } catch (err) {
      setStatusErrorByNodeId((errors) => ({ ...errors, [itemId]: failureReason(err) }));
    }
  };

  const runPull = async (pull: {
    itemId: string;
    branch: string;
    baseBranch: string;
    strategy: "merge" | "rebase";
    dirtyWorktreeAction: "" | "commit";
    commitMessage: string;
  }) => {
    if (!workQueueClient) return;
    const { itemId, branch } = pull;
    if (branchMutatingNodeIds.has(itemId)) return;
    setBranchMutatingNodeIds((prev) => new Set(prev).add(itemId));
    setSyncErrorByNodeId((prev) => withoutNode(prev, itemId));
    try {
      const res = await workQueueClient.pullBaseIntoBranch({
        sessionToken,
        stack: address,
        itemId,
        baseBranch: pull.baseBranch,
        strategy: pull.strategy,
        dirtyWorktreeAction: pull.dirtyWorktreeAction,
        commitMessage: pull.commitMessage,
      });
      if (res.resolution) setResolution(branch, res.resolution);
      if (!res.pushed && res.pushError) {
        setSyncErrorByNodeId((errors) => ({
          ...errors,
          [itemId]: unpushedPullReason(pull.baseBranch, branch, res.pushError),
        }));
      }
    } catch (err) {
      setSyncErrorByNodeId((errors) => ({ ...errors, [itemId]: failureReason(err) }));
    } finally {
      setBranchMutatingNodeIds((prev) => withoutNodeInFlight(prev, itemId));
    }
  };

  const handleSyncFromBase = (itemId: string, strategy: "merge" | "rebase") => {
    const node = nodes.find((n) => n.itemId === itemId);
    if (!node?.branch) return;
    if (branchMutatingNodeIds.has(itemId)) return;
    const resolution = branchResolutionByBranch[node.branch];
    const view = baseSyncView(resolution);
    if (!canPullFromBase(view)) return;
    if (resolution?.worktree?.dirty) {
      setDirtyWorktreePrompt({
        itemId,
        branch: node.branch,
        baseBranch: view.baseBranch,
        strategy,
        dirtyPaths: resolution.worktree.dirtyPaths,
      });
      return;
    }
    void runPull({
      itemId,
      branch: node.branch,
      baseBranch: view.baseBranch,
      strategy,
      dirtyWorktreeAction: "",
      commitMessage: "",
    });
  };

  const handleCommitDirtyWorktreeAndPull = (commitMessage: string) => {
    const prompt = dirtyWorktreePrompt;
    if (!prompt) return;
    setDirtyWorktreePrompt(null);
    void runPull({
      itemId: prompt.itemId,
      branch: prompt.branch,
      baseBranch: prompt.baseBranch,
      strategy: prompt.strategy,
      dirtyWorktreeAction: "commit",
      commitMessage,
    });
  };

  return {
    repointErrorByNodeId,
    branchMutatingNodeIds,
    reorderErrorByNodeId,
    reorderingNodeIds,
    syncErrorByNodeId,
    statusErrorByNodeId,
    dirtyWorktreePrompt,
    setDirtyWorktreePrompt,
    onRepoint: handleRepoint,
    onReorder: handleReorder,
    onMove: handleMove,
    onSetStatus: handleSetStatus,
    onSyncFromBase: handleSyncFromBase,
    onCommitDirtyWorktreeAndPull: handleCommitDirtyWorktreeAndPull,
  };
}
