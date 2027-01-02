import type { WorkItem } from "./workQueue";

/** The keys of the signals the daemon writes for a hold (`#queue-truth` 6/12) start with this. */
const HOLD_SIGNAL_PREFIX = "limits.";

/**
 * Why `node` is held although its needs are met — the text of each `limits.*` signal the daemon set
 * on it (`held: CI slots 2/2`), in the order the daemon wrote them. Empty when nothing holds it.
 *
 * A hold is readiness, never enforcement: it is shown on the row and in Start's warning, and Start
 * still works.
 */
export function heldReasons(node: WorkItem): string[] {
  return (node.signals ?? []).filter((signal) => signal.key.startsWith(HOLD_SIGNAL_PREFIX)).map((signal) => signal.text);
}
