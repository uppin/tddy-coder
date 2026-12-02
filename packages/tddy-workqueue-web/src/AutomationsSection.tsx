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

export function AutomationsSection(props: AutomationsSectionProps): React.ReactElement | null {
  void props;
  // TODO(web-list): implement
  return null;
}
