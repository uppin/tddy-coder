import React from "react";
import { Hourglass, Play, TriangleAlert } from "lucide-react";
import { Button, Popover, PopoverContent, PopoverTrigger } from "tddy-ui-web";
import { WorkItemStatusIcon, type SessionActivity, type TaskStatusView } from "./WorkItemStatusIcon";
import type { WorkItem } from "./workQueue";

/** What {@link WorkItemRowCta} needs from its row. */
export interface WorkItemRowCtaProps {
  node: WorkItem;
  /** The row's session exists (not orphaned): the slot holds its status chip, not Start. */
  spawned: boolean;
  taskStatus: TaskStatusView;
  /** The child's phase — the chip's tooltip and accessible text. */
  phaseText: string;
  /** The session is in progress, by any source. */
  active: boolean;
  boundSessionId: string;
  onOpenSession?: (sessionId: string) => void;
  renderActivity?: (paint: (activity: SessionActivity | null) => React.ReactNode) => React.ReactNode;
  /** A blocker other than a parent's missing branch: Start is marked, never disabled. */
  blocked: boolean;
  blockerSummary: string;
  starting: boolean;
  onStartSession: (node: WorkItem) => void;
}

/**
 * The row's one call to action, in front of its title: the live child's status chip — the task's
 * status as its shape, the session's activity as its colour, and a link to the session when one is
 * bound — or the Start-session button.
 */
export function WorkItemRowCta({
  node,
  spawned,
  taskStatus,
  phaseText,
  active,
  boundSessionId,
  onOpenSession,
  renderActivity,
  blocked,
  blockerSummary,
  starting,
  onStartSession,
}: WorkItemRowCtaProps): React.ReactElement {
  // The task's standing and its session's activity in one icon, in the Start control's place: the
  // shape is the task's status, the colour is what its session is doing.
  const paintStatusIcon = (activity: SessionActivity | null) => (
    <WorkItemStatusIcon status={taskStatus} activity={activity} testId={`work-item-status-icon-${node.itemId}`} />
  );
  const statusChip = (
    <span
      data-testid={`work-item-status-chip-${node.itemId}`}
      data-active={active || undefined}
      title={`Session attached — ${phaseText}`}
      className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-md hover:bg-muted"
    >
      {renderActivity ? renderActivity(paintStatusIcon) : paintStatusIcon(null)}
      <span className="sr-only">{phaseText}</span>
    </span>
  );
  // The chip becomes a control only when there is a session to select *and* a way to select it.
  const canOpenBoundSession = Boolean(boundSessionId) && Boolean(onOpenSession);
  {/* One CTA slot, two occupants: the live child's status chip, or the Start-session button —
      marked when blocked rather than replaced or disabled, since it is the control that
      recovers a node the blockers may only *believe* is unstartable. */}
  return spawned ? (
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
      variant={blocked ? "warning" : "default"}
      disabled={starting}
      aria-label="Start session"
      title={blockerSummary || "Start session"}
      onClick={() => onStartSession(node)}
    >
      {blocked ? (
        <TriangleAlert data-testid={`work-item-start-session-blocked-icon-${node.itemId}`} />
      ) : (
        <Play />
      )}
    </Button>
  );
}

/**
 * The wait of a planned child on its parents' branches, on the row's second line: an hourglass whose
 * popover names them. Renders nothing when the row waits on nothing.
 */
export function WorkItemWaitingOn({
  itemId,
  waitingOn,
}: {
  itemId: string;
  waitingOn: string[];
}): React.ReactElement | null {
  {/* Waiting on a parent's branch is the normal state of a planned child, not an alarm — the
      wait is explained under Start, at the end of the second line, in a popover that opens on
      click and closes on Escape, outside click or a second click. Anchored under its own
      trigger, which sits below the title, so it never covers the title however it wraps. */}
  if (waitingOn.length === 0) return null;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          data-testid={`work-item-start-waiting-${itemId}`}
          aria-label={`Waiting on ${waitingOn.join(", ")} to create its branch`}
          title={`Waiting on ${waitingOn.join(", ")} to create its branch`}
          className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-md border border-border bg-background text-muted-foreground hover:bg-muted"
        >
          <Hourglass className="h-3.5 w-3.5" />
        </button>
      </PopoverTrigger>
      <PopoverContent data-testid={`work-item-start-waiting-popover-${itemId}`} side="bottom">
        {waitingOn.length === 1
          ? `waits on ${waitingOn[0]} to create its branch`
          : `waits on ${waitingOn.join(", ")} to create their branches`}
      </PopoverContent>
    </Popover>
  );
}
