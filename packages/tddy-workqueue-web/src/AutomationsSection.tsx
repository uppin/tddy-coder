/**
 * The operator's read-only view of a project's automations (`#automations` 4/4): an "Automations"
 * section of the Work queue pane listing each automation with its trigger and action as the daemon
 * words them, whether it is enabled, when it runs next, what its last run did, and whether a run waits
 * for its target to become idle.
 *
 * Editing stays with the orchestrator's tools; the section only reads.
 *
 * Changeset: docs/dev/1-WIP/2026-12-02-automations-web-list.md
 */

import type React from "react";

/** What an automation's last run did. */
export interface AutomationLastRunView {
  atUnixMs: number;
  /** `delivered`, `failed`, `skipped` or `coalesced`. */
  outcome: string;
  /** A failed run's refusal, a skipped run's reason; empty otherwise. */
  detail: string;
}

/** One automation as the section shows it. */
export interface AutomationView {
  automationId: string;
  name: string;
  enabled: boolean;
  triggerSummary: string;
  actionSummary: string;
  targetSessionId: string;
  createdBySessionId: string;
  /** `null` for a disabled or event-triggered automation. */
  nextRunAtUnixMs: number | null;
  lastRun: AutomationLastRunView | null;
  /** The session a pending run waits for, and since when; `null` when nothing waits. */
  pending: { sinceUnixMs: number; waitingForSessionId: string } | null;
}

export interface AutomationsSectionProps {
  automations: ReadonlyArray<AutomationView>;
  /** The clock "in 4 min" / "12 min ago" are worded against. */
  nowUnixMs: number;
  /** Why the list could not be read; `null` while it can. */
  error: string | null;
}

/** A session id as the operator reads it — its first eight characters, as git names a commit. */
function short(sessionId: string): string {
  return sessionId.slice(0, 8);
}

/** How far a moment is from `now`, whole units down: `30 s`, `5 min`, `2 h 5 min`. */
function wholeUnits(untilUnixMs: number, nowUnixMs: number): string {
  const seconds = Math.abs(nowUnixMs - untilUnixMs) / 1000;
  if (seconds < 60) return `${Math.floor(seconds)} s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

/** A future moment as "in 4 min", a past one as "12 min ago". */
function relative(atUnixMs: number, nowUnixMs: number): string {
  return atUnixMs > nowUnixMs
    ? `in ${wholeUnits(atUnixMs, nowUnixMs)}`
    : `${wholeUnits(atUnixMs, nowUnixMs)} ago`;
}

/** The absolute moment a tooltip words. */
function absolute(atUnixMs: number): string {
  return new Date(atUnixMs).toLocaleString();
}

/** What the last run did: `delivered 12 min ago`, `skipped 10 min ago — target_stopped`. */
function lastRunWording(lastRun: AutomationLastRunView, nowUnixMs: number): string {
  const detail = lastRun.detail === "" ? "" : ` — ${lastRun.detail}`;
  return `${lastRun.outcome} ${relative(lastRun.atUnixMs, nowUnixMs)}${detail}`;
}

export function AutomationsSection(props: AutomationsSectionProps): React.ReactElement | null {
  const { automations, nowUnixMs, error } = props;
  return (
    <section data-testid="automations-section" className="mt-3">
      <h3 className="px-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
        Automations
      </h3>
      {error !== null ? (
        <div data-testid="automations-error" className="px-2 py-1 text-xs text-destructive">
          {error}
        </div>
      ) : automations.length === 0 ? (
        <div data-testid="automations-empty" className="px-2 py-1 text-xs text-muted-foreground">
          No automations
        </div>
      ) : (
        <ul className="px-1">
          {automations.map((automation) => (
            <li
              key={automation.automationId}
              data-testid={`automation-${automation.automationId}`}
              data-enabled={automation.enabled ? "true" : "false"}
              className={`rounded px-1 py-1.5 text-xs ${automation.enabled ? "" : "opacity-50"}`}
            >
              <span className="block truncate text-foreground">
                {automation.name}
                {automation.enabled ? "" : " — disabled"}
              </span>
              <span className="block truncate text-muted-foreground">
                {automation.triggerSummary} → {automation.actionSummary}
              </span>
              <span className="block truncate text-muted-foreground">
                {automation.nextRunAtUnixMs === null ? (
                  "no run scheduled"
                ) : (
                  <span title={absolute(automation.nextRunAtUnixMs)}>
                    next run {relative(automation.nextRunAtUnixMs, nowUnixMs)}
                  </span>
                )}
                {automation.lastRun === null ? null : (
                  <span title={absolute(automation.lastRun.atUnixMs)}>
                    {" · "}
                    {lastRunWording(automation.lastRun, nowUnixMs)}
                  </span>
                )}
              </span>
              {automation.pending === null ? null : (
                <span
                  data-testid={`automation-pending-${automation.automationId}`}
                  className="block text-muted-foreground"
                >
                  pending — waiting for {short(automation.pending.waitingForSessionId)} to become
                  idle
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
