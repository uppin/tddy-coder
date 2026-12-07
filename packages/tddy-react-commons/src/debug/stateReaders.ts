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

/** The registered readers, by name. A second registration of a name replaces the first, so the
 *  map holds one read per name; an unregister function closes over the name and removes whatever is
 *  registered under it when it runs. */
const readers = new Map<string, () => unknown>();

/** Register `read` under `name`; returns the unregister function. A second registration of a name
 *  replaces the first. */
export function registerDebugStateReader(name: string, read: () => unknown): () => void {
  readers.set(name, read);
  return () => {
    readers.delete(name);
  };
}

/** The registered reader names, sorted. */
export function listDebugStateReaders(): readonly string[] {
  return [...readers.keys()].sort();
}

/** Read `name`, capped at `cap` characters; `undefined` for a name nobody registered. */
export function readDebugState(
  name: string,
  cap: number = DEBUG_STATE_CAP,
): DebugStateValue | undefined {
  const read = readers.get(name);
  if (!read) return undefined;

  // One broken store must not fail the tool: a throw is answered as an error value.
  let value: unknown;
  try {
    value = read();
  } catch (error) {
    value = { error: error instanceof Error ? error.message : String(error) };
  }
  const asJson = JSON.stringify(value) ?? "null";
  if (asJson.length <= cap) {
    return { name, json: asJson, truncated: false };
  }
  return { name, json: asJson.slice(0, cap) + DEBUG_STATE_TRUNCATION_MARKER, truncated: true };
}
