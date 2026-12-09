import { SessionLiveness, type SessionEntry } from "tddy-client-web/gen/session_pb";

/**
 * How live a listed session is (`#live-truth` 4/5), as the drawer reads it.
 *
 * A listing from a daemon that predates `liveness` carries `UNSPECIFIED`, read from `isActive`:
 * live when active, stopped otherwise — a compatibility mapping for peers on older builds the
 * operator consented to on 2026-12-07.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-07-drawer-liveness-indicators.md
 */
/** The liveness a listing resolves to: `UNSPECIFIED` is always read from `isActive`, never returned. */
export type ResolvedSessionLiveness = Exclude<SessionLiveness, SessionLiveness.UNSPECIFIED>;

export function livenessOf(
  session: Pick<SessionEntry, "isActive" | "liveness">,
): ResolvedSessionLiveness {
  // A listing that omits the field entirely — not even `UNSPECIFIED` — is the same old-peer case.
  const reported = session.liveness === undefined ? SessionLiveness.UNSPECIFIED : session.liveness;
  if (reported !== SessionLiveness.UNSPECIFIED) {
    return reported;
  }
  // TODO(remove once every daemon sends liveness): the UNSPECIFIED mapping
  return session.isActive ? SessionLiveness.LIVE : SessionLiveness.STOPPED;
}
