/**
 * The operator's view of an orchestrator's pending waits: a count at the top of the Work queue pane,
 * whose dropdown lists each wait — what it waits for and since when — with a Cancel button.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
 */

import type React from "react";

/** One pending wait as the indicator shows it. */
export interface PendingWaitView {
  waitId: string;
  /** The orchestrator session waiting. */
  ownerSessionId: string;
  watchIds: string[];
  sessionIds: string[];
  kinds: string[];
  startedAtUnixMs: number;
  deadlineUnixMs: number;
}

export interface PendingWaitsIndicatorProps {
  waits: ReadonlyArray<PendingWaitView>;
  /** The clock the "since" is worded against. */
  nowUnixMs: number;
  onCancel: (waitId: string) => void;
}

// TODO: renders nothing until the indicator is built.
export function PendingWaitsIndicator(_props: PendingWaitsIndicatorProps): React.ReactElement | null {
  return null;
}
