/**
 * A session's start as the session list shows it (`#start-tab` 4/8): the view model the drawer
 * renders a start row from, and the folds that keep a list of them current as the host's
 * `WatchSessions` feed says what changed.
 *
 * A start is known by its host and its task (`daemonInstanceId` + `taskId`). It is listed while it
 * runs, until its session is listed once it succeeded, and until dismissed once it failed or was
 * cancelled — the daemon decides which starts it sends; the drawer drops a succeeded one the moment
 * the session it names is in the list, so the row and the session never show together.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import type { SessionEntry, SessionListEvent, SessionStartEntry } from "tddy-client-web/gen/session_pb";

/** Where a start is: running, ended with a session, failed, or cancelled. */
export type SessionStartPhase = "running" | "succeeded" | "failed" | "cancelled";

/** One listed start, as a row shows it. */
export interface SessionStart {
  taskId: string;
  daemonInstanceId: string;
  /** The project it starts in; `""` lands the row in the **Other** group. */
  projectId: string;
  /** What the row calls it: its display name, else its agent and session type. */
  label: string;
  state: SessionStartPhase;
  /** The start's newest progress line. */
  latestLine: string;
  /** Why it failed; `""` otherwise. */
  error: string;
  /** The session it created; `""` until it succeeded. */
  sessionId: string;
  startedUnixMs: number;
}

/** The row's view of a listed start entry. */
export function sessionStartOf(entry: SessionStartEntry): SessionStart {
  // TODO(start-rows): implement
  void entry;
  return {
    taskId: "",
    daemonInstanceId: "",
    projectId: "",
    label: "",
    state: "running",
    latestLine: "",
    error: "",
    sessionId: "",
    startedUnixMs: 0,
  };
}

/**
 * `starts` after one list event: a snapshot replaces them, a `startUpsert` replaces or adds the one
 * with its host and task, a `startRemoved` drops it; any other event leaves them as they are.
 */
export function startsAfter(starts: readonly SessionStart[], event: SessionListEvent): SessionStart[] {
  // TODO(start-rows): implement
  void event;
  return [...starts];
}

/** `starts` without those whose session is already in `sessions`. */
export function startsWithoutListedSessions(
  starts: readonly SessionStart[],
  sessions: readonly SessionEntry[],
): SessionStart[] {
  // TODO(start-rows): implement
  void sessions;
  return [...starts];
}
