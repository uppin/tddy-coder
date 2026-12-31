import React from "react";
import { LandPropagateContext, PropagateMenuItem, PropagationNotice } from "./landPropagate";
import { OverflowMenu } from "./OverflowMenu";
import { ChevronDown, ChevronRight, Hourglass, Play, TriangleAlert } from "lucide-react";
import { Button, Popover, PopoverContent, PopoverTrigger } from "tddy-ui-web";
import type { BranchResolution } from "tddy-client-web/gen/work_queue_pb";
import { baseSyncView, canPullFromBase } from "./baseSyncStatus";
import { isNodeOrphaned } from "./isNodeOrphaned";
import type { StackChildSession } from "./workItemSessions";
import { WorkItemFilesBadge } from "./WorkItemFiles";
import { WorkItemBehindBadge } from "./WorkItemChainHealth";
import { WorkItemCommitCounts } from "./workItemCommitCounts";
import { WorkItemPrBadge } from "./WorkItemPrBadge";
import { WorkItemRowBadges, isFinishedStatus } from "./WorkItemRowBadges";
import { WorkItemRowDetails } from "./WorkItemRowDetails";
import { WorkItemStatusIcon, taskStatusOf, type SessionActivity } from "./WorkItemStatusIcon";
import { WorkItemStatusControl } from "./WorkItemStatusControl";
import type { StartBlocker } from "./startBlockers";
import type { WorkItem } from "./workQueue";

export interface WorkItemRowProps {
  node: WorkItem;
  onStartSession: (node: WorkItem) => void;
  starting: boolean;
  /** True when a live session owns this node's branch (shows the in-progress indicator). */
  inProgress?: boolean;
  /**
   * One-call branch resolution (worktree + in-progress session + PR) for this node's branch, from
   * `QueryBranch`. It is the only source of the row's PR link/state — the row makes no second PR
   * lookup — and it also drives the worktree indicator, the in-progress badge, and whether the
   * node's recorded child session still exists.
   */
  resolution?: BranchResolution;
  /**
   * True when the node can be repointed: a predecessor has merged, or its base cannot be resolved
   * right now (any cause) — see `WorkItemList`.
   */
  canRepoint?: boolean;
  /** Repoint this node onto {@link repointTarget} — drops the parents that do not own that branch. */
  onRepoint?: (itemId: string) => void;
  /**
   * The branch a repoint would land this node on, named by the control so the operator knows where
   * the node goes before clicking. Empty when the project records no default branch, in which case
   * the control says "default branch" and the daemon resolves the real ref (D20).
   */
  repointTarget?: string;
  /** The daemon's reason for refusing or failing this node's last repoint, shown inline. */
  repointError?: string;
  /**
   * True while a mutation of this node's branch is in flight — a repoint or a pull from its base.
   *
   * One flag rather than one per operation, because it disables the same three controls either way:
   * repoint rebases and force-pushes the branch, and a pull merges or rebases the base into that very
   * branch. Any two of them running side by side is destructive rather than merely wasteful, and the
   * post-merge state where a node is both repointable *and* behind its new base is the normal one —
   * so "a repoint is running" and "a pull is running" are not a distinction a control can act on.
   * Each failure still reports itself separately (see {@link repointError} and {@link syncError}).
   */
  branchMutating?: boolean;
  /** False on the first row of the rendered order — its move-up control is inert. */
  canMoveUp?: boolean;
  /** False on the last row of the rendered order — its move-down control is inert. */
  canMoveDown?: boolean;
  /** Move this node one position in the persisted reading order. */
  onReorder?: (itemId: string, direction: "up" | "down") => void;
  /** The daemon's reason for refusing or failing this node's last reorder, shown inline. */
  reorderError?: string;
  /** True while this node's reorder is in flight — both of its controls are disabled until it settles. */
  reordering?: boolean;
  /**
   * Pull this node's base into its branch. Rendered only when the branch is cleanly behind, so the
   * strategy is the operator's only remaining choice — the base comes from the comparison itself.
   */
  onSyncFromBase?: (itemId: string, strategy: "merge" | "rebase") => void;
  /**
   * What the operator is told about this node's last pull from its base, shown inline. Either the
   * daemon's reason for refusing or failing it, or — for a pull that landed locally but whose push
   * did not (D32) — that the work is in the branch and not yet on the remote.
   */
  syncError?: string;
  /** The daemon's reason for refusing or failing this node's last status set, shown inline. */
  statusError?: string;
  /**
   * Every reason a spawn cannot succeed right now, each with the text to show. It never replaces the
   * Start-session button and never suppresses any of the row's own information (D16): the row is the
   * only place a planned PR's title, description, branch, base and PR live, and a blocked operator
   * needs all of it. Nor does it *disable* the button any more (D42) — see the button itself.
   */
  blockers?: StartBlocker[];
  /** The base branch the row states its child worktree would be created from. */
  baseBranchLabel?: string;
  /** True when this row's detail body is revealed. The row itself holds no state — see `WorkItemList`. */
  expanded?: boolean;
  /** Reveal or hide this row's detail body. */
  onToggleExpanded?: (itemId: string) => void;
  /** The titles of the planned PRs this node is stacked on — see `parentTitles`. */
  parentTitles?: string[];
  /**
   * The child session this row's status chip opens, resolved by `boundChildSession`. Empty when
   * neither the plan's recorded child nor the branch's current owner is a session the caller knows,
   * in which case the chip stays plain text rather than offering a control that selects nothing.
   */
  boundSessionId?: string;
  /** Select and attach {@link boundSessionId}, exactly as clicking that session in the drawer does. */
  onOpenSession?: (sessionId: string) => void;
  /**
   * The GitHub PR found for this node's **planned** branch name, for a node that owns no branch —
   * the `pr` leg, and only that leg, of its `branch_suggestion`'s resolution (D41).
   *
   * The `pr` leg asks the GitHub API by head branch, so it is the one leg of `QueryBranch` that
   * survives the host boundary and the one that can answer for a branch this daemon cannot see. The
   * other legs of that resolution describe a ref that does not exist and never reach the row, which
   * is why this prop carries the leg rather than the whole resolution: a suggestion is a planned
   * name, not a ref (D1), and letting it feed the base line, the blockers or the branch line would
   * unblock a spawn onto something nothing created.
   */
  workItem?: BranchResolution["pr"];
  /**
   * The child session working this node, resolved over the whole fleet by `nodeChildSession` — the
   * session the row's status chip names, opens, and reads its in-progress badge from.
   *
   * Present for a child on **any** host, which is what makes it authoritative where `resolution` is
   * not: `QueryBranch`'s session leg only reads the queried daemon's own sessions directory, so it
   * reports `exists = false` for a live cross-host child (D40).
   *
   * Its third leg is "whoever owns this branch right now", which answers a question about the
   * *branch*, not about the node's own child — so it is deliberately not what the orphan verdict
   * reads. See {@link identityChildSession}.
   */
  childSession?: StackChildSession;
  /**
   * The child session that claims **this node** — `nodeChildSessionByIdentity`, the same join
   * without its branch-ownership leg — and the only evidence the orphan verdict is entitled to.
   *
   * A resolution reporting `session.exists = false` means "not on the daemon I asked", so presence is
   * what overrides it (D40, amending D7). But only a positive claim on this node proves *this node's*
   * child exists: a fresh session picking up the branch after the recorded child was deleted is the
   * very D7 orphan the recovery CTA exists for, and reading it as proof would leave the row claiming a
   * child it no longer has, with no control left to start a new one.
   */
  identityChildSession?: StackChildSession;
  /** The drag handle at the row's right edge, rendered by the list that owns the drag. */
  dragHandle?: React.ReactNode;
  /**
   * Paints the attached session's status icon in its activity colour: the host reads the session's
   * activity and calls `paint` with it (`null` when it does not know the session). Absent: the icon
   * is painted with no activity.
   */
  renderActivity?: (paint: (activity: SessionActivity | null) => React.ReactNode) => React.ReactNode;
  /**
   * Set this item's explicit lifecycle status (a `blocked` one carries its reason), or clear it
   * with kind `derived`. Absent: the row offers no status menu.
   */
  onSetStatus?: (itemId: string, kind: string, note?: string) => void;
}

/**
 * A single row in the planned-PR list, in three regions — one per block of the returned markup:
 *
 * - a **summary header** — the expand/collapse toggle carrying the title, then
 *   {@link WorkItemRowBadges} and the CTA slot *beside* it rather than inside it (a button nested
 *   in a button is invalid markup, and would swallow the Start-session click into an expand);
 * - a **detail body** ({@link WorkItemRowDetails}) holding everything else the node knows and the
 *   controls that act on its branch and its position;
 * - an **always-visible footer** for blockers and refusals. These stay outside the collapse boundary
 *   (D22): a reason the operator has to expand a row to discover is a fresh dead end — which is why
 *   it is the row itself, not the detail body, that renders them.
 *
 * The CTA slot holds either the live child's status chip — clickable when a bound session resolves —
 * or the Start-session button, which stays pressable and takes a warning colour when a spawn is
 * blocked (D42, amending D16; D16 itself reversed the earlier indicator that replaced the row's
 * contents).
 */
export function WorkItemRow({
  node,
  onStartSession,
  starting,
  inProgress = false,
  resolution,
  canRepoint = false,
  onRepoint,
  repointTarget = "",
  repointError = "",
  branchMutating = false,
  canMoveUp = false,
  canMoveDown = false,
  onReorder,
  reorderError = "",
  reordering = false,
  onSyncFromBase,
  syncError = "",
  statusError = "",
  blockers = [],
  baseBranchLabel = "",
  expanded = false,
  onToggleExpanded,
  parentTitles = [],
  boundSessionId = "",
  onOpenSession,
  workItem,
  childSession,
  identityChildSession,
  dragHandle,
  renderActivity,
  onSetStatus,
}: WorkItemRowProps) {
  // A node whose recorded child session has been deleted is workable again, so it shows the CTA
  // rather than a status chip for a session that no longer exists.
  // The PR the row states: the one found for its branch, else for its planned name.
  const foundPr = resolution?.pr?.exists ? resolution.pr : workItem?.exists ? workItem : undefined;
  const isSpawned = Boolean(node.sessionId) && !isNodeOrphaned(node, resolution, identityChildSession);
  // A session is in progress when any source says so: `QueryBranch` resolves it server-side by branch
  // on one host, `inProgress` comes from the session list the caller already holds, and
  // `childSession` is the one that crosses the host boundary.
  const inProgressEffective =
    inProgress ||
    Boolean(childSession?.isActive) ||
    Boolean(resolution?.session?.exists && resolution.session.isActive);
  // The blockers advise a Start-session button that still works, so they are silent for a node that
  // has already been spawned: its child exists, and nothing about a base it will never be created
  // from is news.
  // Waiting on a parent that has not created its branch yet is the normal state of a planned child,
  // not a dead end (D22/D42 amendment): it gets no warning colour, no alarm footer, and no blocked
  // icon — only a small trigger beside Start that explains the wait. Every other blocker kind keeps
  // the alarm.
  const waitingOn = !isSpawned && blockers.every((blocker) => blocker.kind === "parent-has-no-branch")
    ? blockers.map((blocker) => blocker.kind === "parent-has-no-branch" ? blocker.parentTitle : "")
      .filter(Boolean)
    : [];
  const isBlocked = !isSpawned && blockers.length > 0 && waitingOn.length === 0;
  // The same reasons as the warning, on the button itself, so hovering the control answers why it is
  // marked before it is pressed.
  const blockerSummary = blockers.map((b) => b.message).join("; ");
  // The chip becomes a control only when there is a session to select *and* a way to select it.
  const canOpenBoundSession = Boolean(boundSessionId) && Boolean(onOpenSession);
  // How the branch stands against the base the daemon actually compared it to. "Unknown" (an
  // unanswered poll, or a daemon that reports no comparison) renders nothing at all — a row says
  // nothing it does not know, and a failed comparison is never shown as clean (D27).
  const baseSync = baseSyncView(resolution);
  // The pull is offered only from a clean behind-count, and only for a branch there is something to
  // pull into: an unspawned node owns no branch to merge the base into. Holding the comparison
  // itself rather than a flag is what lets the controls name the count and the base they promise.
  const pullFromBase = canPullFromBase(baseSync) && node.branch ? baseSync : null;

  // The detail body's own id, so the header toggle can name what it reveals (`aria-controls`) rather
  // than leaving a screen reader to infer the relationship from document order.
  const detailsId = `work-item-details-${node.itemId}`;
  // The "⋯" menu holds Propagate — which needs a branch to rebase and the daemon's calls to do it —
  // and Set status, offered wherever the caller can set one.
  const landPropagate = React.useContext(LandPropagateContext);
  const canPropagate = Boolean(node.branch) && landPropagate !== null;
  const hasMenu = canPropagate || Boolean(onSetStatus);

  // The attached session in the Start control's own box, the activity dot where Play's arrow was; the
  // phase is its tooltip and its accessible text.
  const phaseText = node.prStatus?.phase || node.childState || "spawned";
  const inProgressMarker = inProgressEffective ? (
    <span data-testid={`work-item-in-progress-${node.itemId}`} className="sr-only">
      in progress
    </span>
  ) : null;
  // The task's standing and its session's activity in one icon, in the Start control's place: the
  // shape is the task's status, the colour is what its session is doing.
  const taskStatus = taskStatusOf(node, foundPr?.state);
  const paintStatusIcon = (activity: SessionActivity | null) => (
    <WorkItemStatusIcon status={taskStatus} activity={activity} testId={`work-item-status-icon-${node.itemId}`} />
  );
  const statusChip = (
    <span
      data-testid={`work-item-status-chip-${node.itemId}`}
      data-active={inProgressEffective || undefined}
      title={`Session attached — ${phaseText}`}
      className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-md hover:bg-muted"
    >
      {renderActivity ? renderActivity(paintStatusIcon) : paintStatusIcon(null)}
      <span className="sr-only">{phaseText}</span>
    </span>
  );

  return (
    <div
      data-testid={`work-item-row-${node.itemId}`}
      data-finished={isFinishedStatus(node.internalStatus) || undefined}
      className={`relative flex flex-col gap-1 rounded-md border border-border px-3 py-2 ${
        isFinishedStatus(node.internalStatus) ? "opacity-60" : ""
      }`}
    >
      <WorkItemBehindBadge itemId={node.itemId} baseSync={baseSync} />
      {/* Line 1: the row's one call to action in front — the status icon of its session, or Start —
          then the title in full, wrapping as it needs, with the PR at its tail, and the drag handle
          at the end. */}
      <div className="flex items-start gap-x-2">
        {/* One CTA slot, two occupants: the live child's status chip, or the Start-session button —
            marked when blocked rather than replaced or disabled, since it is the control that
            recovers a node the blockers may only *believe* is unstartable. */}
        {isSpawned ? (
          canOpenBoundSession ? (
            // The chip is wrapped rather than relabelled, so its own contract is untouched: it still
            // reads the child's phase and still answers to `work-item-status-chip-<itemId>`. The
            // accessible name is stated rather than left to the chip's own text, which would
            // otherwise announce the phase alone ("spawned, button") with no hint that it navigates
            // — `title` does not override content-derived naming.
            <button
              type="button"
              data-testid={`work-item-session-${node.itemId}`}
              aria-label={`Open child session ${boundSessionId} for ${node.title}`}
              title={`Open child session ${boundSessionId}`}
              onClick={() => onOpenSession?.(boundSessionId)}
              className="flex flex-shrink-0 items-center"
            >
              {statusChip}
            </button>
          ) : (
            statusChip
          )
        ) : (
          // Never disabled by a blocker (D42, amending D16). Two of the three blocker kinds are
          // derived from local-only false negatives — `remote.exists` reads absent for any branch
          // pushed from another host until this clone fetches, and `parent-has-no-branch` is true
          // for every parent whose node link was written on the wrong host — so a gate that cannot
          // see half the fleet has to advise rather than refuse. The daemon still enforces its own
          // spawn gate, and fails a genuinely impossible spawn there with the real reason, which is
          // strictly more informative than a button that cannot be pressed. `starting` still
          // disables it: that is this row's own in-flight state, not a verdict about the fleet.
          <Button
            data-testid={`work-item-start-session-${node.itemId}`}
            size="icon-sm"
            variant={isBlocked ? "warning" : "default"}
            disabled={starting}
            aria-label="Start session"
            title={blockerSummary || "Start session"}
            onClick={() => onStartSession(node)}
          >
            {isBlocked ? (
              <TriangleAlert data-testid={`work-item-start-session-blocked-icon-${node.itemId}`} />
            ) : (
              <Play />
            )}
          </Button>
        )}
        <div
          data-testid={`work-item-title-${node.itemId}`}
          className="min-w-0 flex-1 text-sm font-medium leading-6 [overflow-wrap:anywhere]"
        >
          {/* A button lays out as one unbreakable box, which would leave the PR no room on the
              title's last line; a `role="button"` span flows as text, so the title wraps like a
              sentence and the PR stays glued to its last word. Keyboard parity: Enter and Space. */}
          <span
            role="button"
            tabIndex={0}
            data-testid={`work-item-toggle-${node.itemId}`}
            aria-expanded={expanded}
            aria-controls={detailsId}
            title={node.title}
            onClick={() => onToggleExpanded?.(node.itemId)}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                onToggleExpanded?.(node.itemId);
              }
            }}
            className="cursor-pointer rounded-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            {expanded ? (
              <ChevronDown className="mr-1 inline h-3.5 w-3.5 align-[-2px] text-muted-foreground" />
            ) : (
              <ChevronRight className="mr-1 inline h-3.5 w-3.5 align-[-2px] text-muted-foreground" />
            )}
            {node.title}
          </span>
          {/* A word joiner: the PR wraps together with the title's last word, never alone. */}
          {"\u2060"}
          <WorkItemPrBadge
            node={node}
            pr={foundPr ? { number: foundPr.number, url: foundPr.url, state: foundPr.state } : undefined}
          />
        </div>
        {/* The row's handles, stacked at its end so they take no line of their own: the drag handle,
            and under it the "⋯" menu of the row's occasional actions. */}
        <div className="flex flex-shrink-0 flex-col items-center gap-0.5">
          {dragHandle}
          {hasMenu && (
            <OverflowMenu testId={`work-item-menu-${node.itemId}`} label={`More actions for ${node.title}`}>
              {canPropagate && <PropagateMenuItem itemId={node.itemId} />}
              {canPropagate && onSetStatus && <div role="separator" className="my-0.5 h-px bg-border" />}
              <WorkItemStatusControl
                itemId={node.itemId}
                status={node.internalStatus}
                started={Boolean(node.branch)}
                onSetStatus={onSetStatus}
              />
            </OverflowMenu>
          )}
        </div>
      </div>
      {/* Line 2: everything else the row states about its branch, and the controls that change it —
          only when there is something to state. */}
      <div
        data-testid={`work-item-meta-${node.itemId}`}
        // Rendered only when something in it shows: hidden while every child renders empty (or is
        // screen-reader-only), so a row with no badges is one line shorter.
        className="flex flex-wrap items-center justify-end gap-x-2 gap-y-1 [&:not(:has(>:not(:empty):not(.sr-only)))]:hidden"
      >
        {/* Everything the row states about its branch without the operator having to expand it —
            a sibling of the toggle above, never a child of it. */}
        <WorkItemFilesBadge itemId={node.itemId} files={node.files} />
        <WorkItemRowBadges
          node={node}
          inProgress={inProgressEffective}
          pr={resolution?.pr}
          workItem={workItem}
          baseSync={baseSync}
        />
        <WorkItemCommitCounts itemId={node.itemId} />
        {canRepoint && (
          <Button
            data-testid={`work-item-repoint-${node.itemId}`}
            size="sm"
            variant="outline"
            disabled={branchMutating}
            onClick={() => onRepoint?.(node.itemId)}
          >
            {/* The target is named so the operator knows where the node lands before clicking, and it
                is the same value sent as `target_base_branch` (D18). An empty target means the project
                records no default branch — only the label degrades (D20). */}
            {repointTarget ? `Repoint to ${repointTarget}` : "Repoint to default branch"}
          </Button>
        )}
        {inProgressMarker}
        {/* Waiting on a parent's branch is the normal state of a planned child, not an alarm — the
            wait is explained under Start, at the end of the second line, in a popover that opens on
            click and closes on Escape, outside click or a second click. Anchored under its own
            trigger, which sits below the title, so it never covers the title however it wraps. */}
        {waitingOn.length > 0 && (
          <Popover>
            <PopoverTrigger asChild>
              <button
                type="button"
                data-testid={`work-item-start-waiting-${node.itemId}`}
                aria-label={`Waiting on ${waitingOn.join(", ")} to create its branch`}
                title={`Waiting on ${waitingOn.join(", ")} to create its branch`}
                className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-md border border-border bg-background text-muted-foreground hover:bg-muted"
              >
                <Hourglass className="h-3.5 w-3.5" />
              </button>
            </PopoverTrigger>
            <PopoverContent data-testid={`work-item-start-waiting-popover-${node.itemId}`} side="bottom">
              {waitingOn.length === 1
                ? `waits on ${waitingOn[0]} to create its branch`
                : `waits on ${waitingOn.join(", ")} to create their branches`}
            </PopoverContent>
          </Popover>
        )}
      </div>
      <PropagationNotice itemId={node.itemId} />
      <WorkItemRowDetails
        node={node}
        id={detailsId}
        expanded={expanded}
        baseBranchLabel={baseBranchLabel}
        worktree={resolution?.worktree}
        parentTitles={parentTitles}
        boundSessionId={boundSessionId}
        baseSync={baseSync}
        pullFromBase={pullFromBase}
        branchMutating={branchMutating}
        onSyncFromBase={onSyncFromBase}
        canMoveUp={canMoveUp}
        canMoveDown={canMoveDown}
        reordering={reordering}
        onReorder={onReorder}
      />
      {/* Each blocking issue in full, on its own line — the marked button's reason, in the row
          rather than only in a tooltip. Outside the collapse boundary (D22). */}
      {isBlocked && (
        <div
          data-testid={`work-item-start-warning-${node.itemId}`}
          className="rounded-md bg-amber-100 px-2 py-0.5 text-xs text-amber-800 dark:bg-amber-900 dark:text-amber-100"
        >
          {blockers.map((blocker) => (
            <span key={blocker.kind} className="block">
              {blocker.message}
            </span>
          ))}
        </div>
      )}
      {/* A refusal the operator cannot see is a fresh dead end: the row stays blocked, so the reason
          it stayed blocked has to be visible. */}
      {repointError && (
        <p
          data-testid={`work-item-repoint-error-${node.itemId}`}
          role="alert"
          className="text-xs text-destructive"
        >
          {repointError}
        </p>
      )}
      {/* A pull that did not happen leaves the row still reading "behind", and a pull that landed
          locally without reaching the remote leaves it reading "in sync" while the PR is not — both
          leave the row unable to state its own truth, so the reason lives outside the collapse
          boundary too: it must stay visible when the row is collapsed. */}
      {syncError && (
        <p
          data-testid={`work-item-sync-error-${node.itemId}`}
          role="alert"
          className="text-xs text-destructive"
        >
          {syncError}
        </p>
      )}
      {/* A refused reorder moves nothing, which is indistinguishable from a click that was
          swallowed unless the row says why. */}
      {reorderError && (
        <p
          data-testid={`work-item-reorder-error-${node.itemId}`}
          role="alert"
          className="text-xs text-destructive"
        >
          {reorderError}
        </p>
      )}
      {/* A refused status set leaves the row carrying its previous status, which reads as a click
          that was swallowed unless the row says why. */}
      {statusError && (
        <p
          data-testid={`work-item-status-error-${node.itemId}`}
          role="alert"
          className="text-xs text-destructive"
        >
          {statusError}
        </p>
      )}
    </div>
  );
}
