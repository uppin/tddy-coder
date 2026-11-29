import React from "react";
import type { BranchResolution } from "tddy-client-web/gen/work_queue_pb";
import type { BaseSyncView } from "./baseSyncStatus";
import type { WorkItem } from "./workQueue";
import { WorkItemAnnotations } from "./WorkItemAnnotations";

export interface WorkItemRowBadgesProps {
  node: WorkItem;
  /** True when a live session owns this node's branch. */
  inProgress: boolean;
  /** The branch's live GitHub PR, from the row's one branch resolution. */
  pr?: BranchResolution["pr"];
  /**
   * The GitHub PR found for the node's **planned** branch name, for a node that owns no branch —
   * the `pr` leg alone of its `branch_suggestion`'s resolution (D41). Rendered exactly as {@link pr}
   * is: a PR is a PR whichever name found it, and the row that plans the branch is the only place it
   * can be shown. The two are never both present, because a node either owns a branch or does not.
   */
  workItem?: BranchResolution["pr"];
  /** How the branch stands against the base the daemon actually compared it to. */
  baseSync: BaseSyncView;
}

/** Tailwind classes for an internal-status badge, keyed by status kind. */
const INTERNAL_STATUS_BADGE_CLASSES: Record<string, string> = {
  "needs-repoint": "bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-100",
  "has-conflicts": "bg-red-100 text-red-800 dark:bg-red-900 dark:text-red-100",
  "ready-to-merge": "bg-green-100 text-green-800 dark:bg-green-900 dark:text-green-100",
  blocked: "bg-red-100 text-red-800 dark:bg-red-900 dark:text-red-100",
};

const BADGE_CLASS = "flex-shrink-0 rounded-full px-2 py-0.5 text-xs";
const MUTED_BADGE_CLASS = `${BADGE_CLASS} bg-muted text-muted-foreground`;

/** The words a status chip reads, where the kind's own spelling is not the operator's wording. */
const INTERNAL_STATUS_LABELS: Record<string, string> = {
  "on-hold": "on hold",
};

/** True when the status says the item needs no further work — the same set the daemon's
 * `ExplicitStatus::is_finished` draws: `done`, `merged`, `closed`. */
export function isFinishedStatus(status: { kind: string } | null | undefined): boolean {
  return status !== null && status !== undefined && ["done", "merged", "closed"].includes(status.kind);
}

/**
 * A planned-PR row's status badges — everything the row states about its branch without the operator
 * having to expand it.
 *
 * A fragment rather than a wrapper element: these are siblings of the row's expand/collapse toggle
 * and of its CTA, sharing the header's flex row. Nesting them inside the toggle would put interactive
 * content in a button and swallow the CTA's own click.
 */
export function WorkItemRowBadges({
  node,
  inProgress,
  pr,
  workItem,
  baseSync,
}: WorkItemRowBadgesProps) {
  // A node owns a branch or it plans one, never both, so one of the two legs answers and the other is
  // absent — the row states whichever PR was actually found.
  const foundPr = pr?.exists ? pr : workItem?.exists ? workItem : undefined;
  // "Could not look up" is deliberately distinct from "this branch has no PR": conflating the two is
  // why a live open PR stayed invisible while the daemon held no GitHub credential.
  const prUnavailable = Boolean(pr?.unavailable) || Boolean(workItem?.unavailable);
  const unavailableReason = pr?.unavailable
    ? pr.unavailableReason
    : (workItem?.unavailableReason ?? "");

  return (
    <>
      {prUnavailable && (
        <span
          data-testid={`work-item-pr-unavailable-${node.itemId}`}
          title={unavailableReason}
          className={MUTED_BADGE_CLASS}
        >
          PR status unavailable
        </span>
      )}
      {/* How the branch stands against its base, live on every poll — one badge, four mutually
          exclusive states, and silence only while the comparison is genuinely unknown. "In sync"
          is a badge rather than silence: without it a healthy row and a row whose poll has not
          answered would look identical. */}
      {baseSync.kind === "behind" && (
        <span
          data-testid={`work-item-base-behind-${node.itemId}`}
          title={`${baseSync.behind} commit${baseSync.behind === 1 ? "" : "s"} on ${baseSync.baseBranch} not in this branch`}
          className={`${BADGE_CLASS} bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-100`}
        >
          {baseSync.behind} behind {baseSync.baseBranch}
        </span>
      )}
      {baseSync.kind === "in-sync" && (
        <span
          data-testid={`work-item-base-in-sync-${node.itemId}`}
          className={`${BADGE_CLASS} bg-green-100 text-green-800 dark:bg-green-900 dark:text-green-100`}
        >
          in sync with {baseSync.baseBranch}
        </span>
      )}
      {baseSync.kind === "conflicts" && (
        <span
          data-testid={`work-item-base-conflicts-${node.itemId}`}
          className={`${BADGE_CLASS} bg-red-100 text-red-800 dark:bg-red-900 dark:text-red-100`}
        >
          conflicts with {baseSync.baseBranch}
        </span>
      )}
      {/* Never rendered as clean: a failed comparison arrives byte-identical to a healthy one, so
          it carries its own discriminator and its own badge (D27). */}
      {baseSync.kind === "unavailable" && (
        <span
          data-testid={`work-item-base-sync-unavailable-${node.itemId}`}
          title={baseSync.reason}
          className={MUTED_BADGE_CLASS}
        >
          base status unavailable
        </span>
      )}
      {node.internalStatus && (
        <>
          {/* A done item needs no work: the green check is its whole status, where a chip would
              repeat the word the check already says. */}
          {node.internalStatus.kind === "done" ? (
            <span
              data-testid={`work-item-done-mark-${node.itemId}`}
              aria-label="done"
              title={node.internalStatus.note ?? undefined}
              className="flex-shrink-0 text-sm font-semibold text-green-600 dark:text-green-400"
            >
              ✓
            </span>
          ) : (
            <span
              data-testid={`work-item-internal-status-badge-${node.itemId}`}
              data-chip="status"
              title={node.internalStatus.note ?? undefined}
              className={`${BADGE_CLASS} truncate max-w-32 ${
                INTERNAL_STATUS_BADGE_CLASSES[node.internalStatus.kind] ??
                "bg-muted text-muted-foreground"
              }`}
            >
              {INTERNAL_STATUS_LABELS[node.internalStatus.kind] ?? node.internalStatus.kind}
            </span>
          )}
        </>
      )}
      <WorkItemAnnotations itemId={node.itemId} labels={node.labels} badges={node.badges} />
    </>
  );
}
