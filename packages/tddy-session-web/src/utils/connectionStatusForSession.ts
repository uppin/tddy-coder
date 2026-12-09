import { SessionLiveness, type SessionEntry } from "tddy-client-web/gen/session_pb";
import { livenessOf } from "./sessionLiveness";

/** Display status token for a session. */
export type ConnectionStatus =
  | "connected"
  | "disconnected"
  | "needs-input"
  /** Not live: held while its target cannot be asked (`#live-truth` 4/5). Sits with the active. */
  | "unreachable"
  /** Not live: was running before the daemon stopped. Sits with the active. */
  | "was-live";

/** Whether `status` is a session whose agent the daemon holds — `connected` or `needs-input`. */
export function isLiveStatus(status: ConnectionStatus): boolean {
  return status === "connected" || status === "needs-input";
}

/**
 * Maps session proto fields to a display status token.
 *
 * - `"unreachable"` — the session is held while its target cannot be asked (`#live-truth` 4/5).
 * - `"was-live"` — the session was running before the daemon stopped.
 * - `"needs-input"` — the session is live AND has a pending elicitation.
 * - `"connected"` — the session is live with no pending elicitation.
 * - `"disconnected"` — the session is stopped, whatever its elicitation flag says.
 *
 * Liveness comes from `livenessOf` (`utils/sessionLiveness.ts`): the field the daemon reports,
 * with an `UNSPECIFIED` listing (an older peer) read from `isActive`. `pendingElicitation` is
 * persisted state that is **not cleared when the agent dies**, so a dead session can still carry
 * it. "Needs input" claims someone is waiting on the operator, and a dead session is not —
 * answering it would reach nothing. Liveness therefore decides first, and the elicitation flag
 * only refines a session that is genuinely alive. This keeps a crashed-mid-elicitation session
 * readable as what it is: dormant, showing its recorded activities, with a Resume button (see
 * docs/ft/web/inactive-session-activities.md).
 */
export function connectionStatusForSession(session: SessionEntry): ConnectionStatus {
  switch (livenessOf(session)) {
    case SessionLiveness.UNREACHABLE:
      return "unreachable";
    case SessionLiveness.WAS_LIVE:
      return "was-live";
    case SessionLiveness.STOPPED:
      return "disconnected";
    case SessionLiveness.LIVE:
      return session.pendingElicitation ? "needs-input" : "connected";
  }
}
