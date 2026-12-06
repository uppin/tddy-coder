/**
 * App state the dashboard explicitly exposes to the app debug tools (`#app-debug` n4, threat T9).
 *
 * A store registers a named reader returning a non-secret slice of itself; nothing is reachable by
 * walking objects. Token, vault and credential stores never register. A reader's JSON is capped;
 * a longer one is cut and marked.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

/** The largest reader result, in characters of JSON. */
export const DEBUG_STATE_CAP = 64 * 1024;

/** Appended to a result cut at the cap. */
export const DEBUG_STATE_TRUNCATION_MARKER = "…[truncated]";

export interface DebugStateValue {
  readonly name: string;
  readonly json: string;
  readonly truncated: boolean;
}

/** Register `read` under `name`; returns the unregister function. A second registration of a name
 *  replaces the first. */
export function registerDebugStateReader(name: string, read: () => unknown): () => void {
  void name;
  void read;
  // TODO(inspect): implement
  throw new Error("TODO(inspect): implement registerDebugStateReader");
}

/** The registered reader names, sorted. */
export function listDebugStateReaders(): readonly string[] {
  // TODO(inspect): implement
  throw new Error("TODO(inspect): implement listDebugStateReaders");
}

/** Read `name`, capped at `cap` characters; `undefined` for a name nobody registered. */
export function readDebugState(name: string, cap: number = DEBUG_STATE_CAP): DebugStateValue | undefined {
  void name;
  void cap;
  // TODO(inspect): implement
  throw new Error("TODO(inspect): implement readDebugState");
}
