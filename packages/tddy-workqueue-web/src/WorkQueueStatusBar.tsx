/**
 * The Work Queue pane's top bar: one line holding the Hosts summary — active and stopped counts, and
 * a yellow indicator while any host is starting or stopping — then, on the right, the pending-waits
 * and Automations icons. Each opens its full section in a popover on hover or tap, so the queue itself starts
 * right under the bar, which a phone's height needs.
 */

import type React from "react";
import { Server, Timer, Zap } from "lucide-react";
import { AutomationsSection, type AutomationsSectionProps } from "./AutomationsSection";
import { HostsRosterSection, type HostsRosterSectionProps } from "./HostsRosterSection";
import { HoverPopover } from "./HoverPopover";
import { hostsSummary } from "./hostsSummary";
import { PendingWaitsList, type PendingWaitsIndicatorProps } from "./PendingWaitsIndicator";

export interface WorkQueueStatusBarProps {
  hosts: HostsRosterSectionProps;
  /** Absent when the project's host cannot be reached for its automations. */
  automations?: AutomationsSectionProps;
  /** Absent when the project's host cannot be reached for its waits. */
  waits?: PendingWaitsIndicatorProps & { error?: string | null };
}

const ICON_TRIGGER =
  "flex h-8 flex-shrink-0 items-center gap-1 rounded-md px-1.5 text-xs hover:bg-muted data-[state=open]:bg-muted";

function Dot({ className, testId }: { className: string; testId?: string }) {
  return <span data-testid={testId} aria-hidden className={`inline-block h-2 w-2 flex-shrink-0 rounded-full ${className}`} />;
}

export function WorkQueueStatusBar({ hosts, automations, waits }: WorkQueueStatusBarProps): React.ReactElement {
  const summary = hostsSummary(hosts.hosts);
  const hostsLabel = hosts.error
    ? `Hosts: ${hosts.error}`
    : `Hosts: ${summary.active} active, ${summary.stopped} stopped${
        summary.transitioning > 0 ? `, ${summary.transitioning} starting or stopping` : ""
      }`;
  const automationCount = automations?.automations.length ?? 0;
  const waitCount = waits?.waits.length ?? 0;

  return (
    <div
      data-testid="work-queue-bar"
      className="flex flex-shrink-0 items-center gap-0.5 border-b border-border px-2 py-1"
    >
      <HoverPopover
        triggerTestId="work-queue-bar-hosts"
        triggerLabel={hostsLabel}
        triggerClassName={`${ICON_TRIGGER} min-w-0 flex-1 gap-2`}
        contentTestId="work-queue-bar-hosts-popover"
        trigger={
          <>
            <Server className="h-4 w-4 flex-shrink-0 text-muted-foreground" aria-hidden />
            {hosts.error ? (
              <span className="flex min-w-0 items-center gap-1 text-destructive">
                <Dot className="bg-destructive" />
                <span className="truncate">hosts unreadable</span>
              </span>
            ) : (
              <>
                <span data-testid="work-queue-bar-hosts-active" className="flex items-center gap-1">
                  <Dot className="bg-green-500" />
                  {summary.active} active
                </span>
                <span data-testid="work-queue-bar-hosts-stopped" className="flex items-center gap-1 text-muted-foreground">
                  <Dot className="bg-muted-foreground/60" />
                  {summary.stopped} stopped
                </span>
                {summary.transitioning > 0 && (
                  <span data-testid="work-queue-bar-hosts-transitioning" className="flex items-center gap-1 text-amber-500">
                    <Dot className="animate-pulse bg-amber-400" testId="work-queue-bar-hosts-starting-indicator" />
                    {summary.transitioning}
                  </span>
                )}
              </>
            )}
          </>
        }
      >
        {/* The section's own top margin is for stacking in the pane; in the popover it sits flush. */}
        <div className="-mt-3">
          <HostsRosterSection {...hosts} />
        </div>
      </HoverPopover>
      <span aria-hidden className="mx-1 h-4 w-px flex-shrink-0 bg-border" />
      {waits && (
        <HoverPopover
          triggerTestId="work-queue-bar-waits"
          triggerLabel={`${waitCount} pending ${waitCount === 1 ? "wait" : "waits"}`}
          triggerClassName={`${ICON_TRIGGER} ${waitCount > 0 ? "text-foreground" : "text-muted-foreground"}`}
          contentTestId="work-queue-bar-waits-popover"
          align="end"
          trigger={
            <>
              <Timer className="h-4 w-4" aria-hidden />
              {waitCount > 0 && <span className="font-semibold">{waitCount}</span>}
              {waits.error && <Dot className="bg-destructive" />}
            </>
          }
        >
          <h3 className="px-2 pt-1 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Pending waits
          </h3>
          {waits.error && <p className="px-2 py-1 text-xs text-destructive">{waits.error}</p>}
          {waitCount === 0 ? (
            <p className="px-2 py-1 text-xs text-muted-foreground">No pending waits</p>
          ) : (
            <PendingWaitsList waits={waits.waits} nowUnixMs={waits.nowUnixMs} onCancel={waits.onCancel} />
          )}
        </HoverPopover>
      )}
      {automations && (
        <HoverPopover
          triggerTestId="work-queue-bar-automations"
          triggerLabel={`${automationCount} ${automationCount === 1 ? "automation" : "automations"}`}
          triggerClassName={`${ICON_TRIGGER} ${automationCount > 0 ? "text-foreground" : "text-muted-foreground"}`}
          contentTestId="work-queue-bar-automations-popover"
          align="end"
          trigger={
            <>
              <Zap className="h-4 w-4" aria-hidden />
              {automationCount > 0 && <span className="font-semibold">{automationCount}</span>}
              {automations.error && <Dot className="bg-destructive" />}
            </>
          }
        >
          <div className="-mt-3">
            <AutomationsSection {...automations} />
          </div>
        </HoverPopover>
      )}
    </div>
  );
}
