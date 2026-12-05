import type React from "react";
import { ChevronRight, MonitorPlay } from "lucide-react";
import { Button } from "tddy-ui-web";
import type { GroupSection } from "./groupedRows";
import type { GroupRollupViewModel } from "./groupRollup";
import type { WorkItem } from "./workQueue";
import { WorkItemAnnotations } from "./WorkItemAnnotations";

/**
 * A group item's row (`#pr-groups` 2/5): collapsed, its title, roll-up phase, `merged/total`,
 * summed checks and attention marker; expanded, its sections — a sub-header per stack
 * (`stack #N`, or `stack` when unregistered) with its members bottom first, then `free PRs` —
 * each member rendered by `renderMember` as a full row.
 *
 * Test ids: `work-item-group-row-<id>`, `work-item-group-toggle-<id>`, `work-item-group-phase-<id>`
 * (`data-phase`), `work-item-group-count-<id>`, `work-item-group-checks-<id>`,
 * `work-item-group-attention-<id>` (its `title` lists each member and reason),
 * `work-item-group-section-<id>-<index>` (`data-kind` `stack` | `free`),
 * `work-item-group-start-session-<id>`, `work-item-group-session-<id>`.
 */
export interface WorkItemGroupRowProps {
  group: WorkItem;
  /** Absent until the status stream has answered for the group. */
  rollup?: GroupRollupViewModel;
  sections: GroupSection[];
  expanded: boolean;
  onToggleExpanded: (groupId: string) => void;
  renderMember: (member: WorkItem) => React.ReactNode;
  /**
   * `#pr-groups` 5/5: Start group session (`work-item-group-start-session-<id>`). Absent: no control.
   */
  onStartGroupSession?: (groupId: string) => void;
  /** Why Start group session is disabled (shown as its title); `null`/absent: it may be pressed. */
  startGroupBlocker?: string | null;
  /**
   * The group's live session, shown on the row (`work-item-group-session-<id>`) with its indicator;
   * clicking it opens the session through `onOpenSession`.
   */
  groupSession?: { sessionId: string; indicator?: React.ReactNode } | null;
  onOpenSession?: (sessionId: string) => void;
}

export function WorkItemGroupRow({
  group,
  rollup,
  sections,
  expanded,
  onToggleExpanded,
  renderMember,
  onStartGroupSession,
  startGroupBlocker,
  groupSession,
  onOpenSession,
}: WorkItemGroupRowProps): React.ReactElement | null {
  const toggleTestId = `work-item-group-toggle-${group.itemId}`;
  // The live group session's chip — the same shape a member row's status chip takes, with the
  // caller-supplied indicator (the drawer's dot) in place of the plain session icon.
  const sessionChip = groupSession ? (
    <span className="flex h-7 flex-shrink-0 items-center justify-center rounded-md border border-border bg-background px-2 text-muted-foreground">
      {groupSession.indicator ?? <MonitorPlay className="h-4 w-4" />}
    </span>
  ) : null;

  return (
    <div
      data-testid={`work-item-group-row-${group.itemId}`}
      className="relative flex flex-col gap-1 rounded-md border border-border px-3 py-2"
    >
      <div className="flex flex-nowrap items-center justify-between gap-x-2">
        <button
          type="button"
          data-testid={toggleTestId}
          aria-expanded={expanded}
          title={group.title}
          onClick={() => onToggleExpanded(group.itemId)}
          className="flex min-w-[120px] flex-[1_1_120px] items-center gap-1 text-left"
        >
          <ChevronRight
            className={`h-3.5 w-3.5 flex-shrink-0 text-muted-foreground transition-transform ${
              expanded ? "rotate-90" : ""
            }`}
          />
          <span className="truncate text-sm font-medium">{group.title}</span>
        </button>
        <WorkItemAnnotations itemId={group.itemId} labels={group.labels} badges={group.badges} />
        {rollup ? (
          <>
            <span
              data-testid={`work-item-group-phase-${group.itemId}`}
              data-phase={rollup.phase}
              className="flex-shrink-0 rounded bg-muted px-1.5 py-0.5 text-xs font-medium text-muted-foreground"
            >
              {rollup.phase}
            </span>
            <span
              data-testid={`work-item-group-count-${group.itemId}`}
              className="flex-shrink-0 text-xs text-muted-foreground"
            >
              {rollup.merged}/{rollup.memberCount} merged
            </span>
            <span
              data-testid={`work-item-group-checks-${group.itemId}`}
              className="flex flex-shrink-0 items-center gap-1.5 text-xs font-semibold"
              title={`Checks summed over the members' heads: ${rollup.checks.failed} failed, ${rollup.checks.succeeded} succeeded${rollup.checks.running > 0 ? `, ${rollup.checks.running} running` : ""}`}
            >
              {rollup.checks.failed > 0 && <span className="text-red-600">{rollup.checks.failed}</span>}
              {rollup.checks.succeeded > 0 && (
                <span className="text-green-600">{rollup.checks.succeeded}</span>
              )}
            </span>
            {rollup.attention.length > 0 && (
              <span
                data-testid={`work-item-group-attention-${group.itemId}`}
                title={rollup.attention.map((entry) => `${entry.itemId}: ${entry.reason}`).join(", ")}
                className="flex-shrink-0 rounded bg-amber-100 px-1.5 py-0.5 text-xs font-semibold text-amber-800 dark:bg-amber-900/40 dark:text-amber-200"
              >
                {rollup.attention.length} need attention
              </span>
            )}
          </>
        ) : (
          <span className="flex-shrink-0 text-xs text-muted-foreground">waiting for status…</span>
        )}
        {onStartGroupSession && (
          <Button
            data-testid={`work-item-group-start-session-${group.itemId}`}
            size="sm"
            variant="outline"
            className="flex-shrink-0"
            disabled={Boolean(startGroupBlocker)}
            title={startGroupBlocker ?? "Start group session"}
            onClick={() => onStartGroupSession(group.itemId)}
          >
            Start group session
          </Button>
        )}
        {/* The group's live session, wrapped rather than relabelled — the same chip-in-button shape
            a member row's status chip takes, so its indicator keeps its own contract. Without a way
            to open sessions it stays a plain chip rather than becoming a control that goes nowhere. */}
        {groupSession &&
          (onOpenSession ? (
            <button
              type="button"
              data-testid={`work-item-group-session-${group.itemId}`}
              title={`Open group session ${groupSession.sessionId}`}
              onClick={() => onOpenSession(groupSession.sessionId)}
              className="flex flex-shrink-0 items-center"
            >
              {sessionChip}
            </button>
          ) : (
            sessionChip
          ))}
      </div>
      {expanded && (
        <div className="flex flex-col gap-2 pl-6">
          {sections.map((section, index) => (
            <section
              key={index}
              data-testid={`work-item-group-section-${group.itemId}-${index}`}
              data-kind={section.kind}
              className="flex flex-col gap-1"
            >
              <h4 className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                {section.kind === "stack"
                  ? section.number === null
                    ? "stack"
                    : `stack #${section.number}`
                  : "free PRs"}
              </h4>
              {section.members.map((member) => (
                <div key={member.itemId}>{renderMember(member)}</div>
              ))}
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
