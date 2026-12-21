/**
 * The drawer's start rows (`#start-tab` 4/8), split out of `SessionDrawer`: the collapsed strip's
 * dots, a project group's rows, the **Other** group for starts whose project has none, and the
 * dismiss state — a refusal stays on its row until a dismiss succeeds.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import React, { useState } from "react";
import { cn } from "tddy-ui-web";
import { SessionProjectGroup } from "./SessionProjectGroup";
import { SessionStartRow } from "./SessionStartRow";
import type { SessionStart } from "./sessionStarts";
import type { DismissOutcome } from "./useDismissSessionStart";

const startKey = (start: SessionStart) => `${start.daemonInstanceId}:${start.taskId}`;

/** Dismiss handling for the drawer's starts: success removes the row, a refusal stays on it. */
export function useStartDismissals(
  onDismissStart: ((start: SessionStart) => Promise<DismissOutcome>) | undefined,
  onRemoveStart: ((daemonInstanceId: string, taskId: string) => void) | undefined,
): {
  dismissRefusals: ReadonlyMap<string, string>;
  handleDismissStart: (start: SessionStart) => void;
} {
  const [dismissRefusals, setDismissRefusals] = useState<ReadonlyMap<string, string>>(new Map());
  const handleDismissStart = (start: SessionStart) => {
    if (!onDismissStart) return;
    void onDismissStart(start).then((outcome) => {
      if (outcome.dismissed) {
        setDismissRefusals((prev) => {
          const next = new Map(prev);
          next.delete(startKey(start));
          return next;
        });
        onRemoveStart?.(start.daemonInstanceId, start.taskId);
      } else {
        setDismissRefusals((prev) => new Map(prev).set(startKey(start), outcome.reason));
      }
    });
  };
  return { dismissRefusals, handleDismissStart };
}

/** The starts that belong in `group`: its own project's, or — for the null group — the rest. */
export function startsOfGroup(
  starts: readonly SessionStart[],
  groupedProjectIds: ReadonlySet<string>,
  group: { projectId: string | null },
): SessionStart[] {
  return starts.filter((s) =>
    group.projectId !== null ? s.projectId === group.projectId : !groupedProjectIds.has(s.projectId),
  );
}

/** One dot per start in the collapsed strip. */
export function StartDots(props: { starts: readonly SessionStart[] }): React.ReactElement {
  return (
    <>
      {props.starts.map((start) => (
        <span
          key={startKey(start)}
          data-testid={`sessions-start-dot-${start.taskId}`}
          title={start.label}
          className={cn(
            "h-2.5 w-2.5 rounded-full",
            start.state === "failed" || start.state === "cancelled"
              ? "bg-destructive"
              : "bg-muted-foreground animate-pulse",
          )}
        />
      ))}
    </>
  );
}

/** A group's start rows, above its sessions. */
export function GroupStartRows(props: {
  starts: readonly SessionStart[];
  onDismiss: (start: SessionStart) => void;
  dismissRefusals: ReadonlyMap<string, string>;
  onOpen?: (start: SessionStart) => void;
}): React.ReactElement {
  return (
    <>
      {props.starts.map((start) => (
        <SessionStartRow
          key={startKey(start)}
          start={start}
          onDismiss={props.onDismiss}
          dismissRefusal={props.dismissRefusals.get(startKey(start)) ?? null}
          onOpen={props.onOpen}
        />
      ))}
    </>
  );
}

/** The **Other** group holding starts whose project has no group of its own, when none exists. */
export function OtherStartsGroup(props: {
  starts: readonly SessionStart[];
  groupedProjectIds: ReadonlySet<string>;
  hasNullGroup: boolean;
  collapsed: boolean;
  onToggle: () => void;
  onDismiss: (start: SessionStart) => void;
  dismissRefusals: ReadonlyMap<string, string>;
  onOpen?: (start: SessionStart) => void;
}): React.ReactElement | null {
  const other = props.starts.filter((s) => !props.groupedProjectIds.has(s.projectId));
  if (props.hasNullGroup || other.length === 0) return null;
  return (
    <SessionProjectGroup
      group={{ projectId: null, label: "Other", sessions: [] }}
      collapsed={props.collapsed}
      onToggle={props.onToggle}
    >
      <GroupStartRows
        starts={other}
        onDismiss={props.onDismiss}
        dismissRefusals={props.dismissRefusals}
        onOpen={props.onOpen}
      />
    </SessionProjectGroup>
  );
}
