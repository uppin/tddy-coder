/**
 * The viewer's terminal viewport, persisted so a reconnect or a page reload lands where they
 * were reading instead of at the live tip.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-13-terminal-scroll-restore.md
 *
 * The position is a distance in lines from the newest end of the foreground pane's scrollback
 * (`0` = following the live tip): absolute line numbers do not survive a snapshot repaint or
 * ring eviction, the distance from the end does. Storage is `sessionStorage` (per-tab, survives
 * a reload, dies with the tab — the `screenId.ts` precedent in this package).
 */

/** Which of the two overlaid panes the viewer was looking at. */
export type TerminalPaneId = "live" | "page";

/** Where the viewer last left one terminal: its foreground pane and its distance from the end. */
export interface PersistedTerminalViewport {
  readonly pane: TerminalPaneId;
  /** Lines above the newest end of the pane's scrollback. `0` follows the live tip. */
  readonly linesFromEnd: number;
}

/** The position a terminal with nothing persisted is in: live, following the tip. */
export const FOLLOWING_THE_TIP: PersistedTerminalViewport = { pane: "live", linesFromEnd: 0 };

/** The `sessionStorage` key one terminal's persisted viewport lives under. */
export function persistedViewportStorageKey(sessionId: string, terminalId: string): string {
  return `tddy.terminalViewport.${sessionId}.${terminalId}`;
}

/** The shape a stored viewport must have; anything else reads as "none was stored". */
function isPersistedTerminalViewport(value: unknown): value is PersistedTerminalViewport {
  if (typeof value !== "object" || value === null) return false;
  const viewport = value as Record<string, unknown>;
  return (
    (viewport.pane === "live" || viewport.pane === "page") &&
    typeof viewport.linesFromEnd === "number" &&
    Number.isSafeInteger(viewport.linesFromEnd) &&
    viewport.linesFromEnd >= 0
  );
}

/** The viewport persisted for one terminal, or {@link FOLLOWING_THE_TIP} when none is. */
export function loadPersistedViewport(
  sessionId: string,
  terminalId: string,
): PersistedTerminalViewport {
  if (typeof sessionStorage === "undefined") return FOLLOWING_THE_TIP;
  const raw = sessionStorage.getItem(persistedViewportStorageKey(sessionId, terminalId));
  if (raw === null) return FOLLOWING_THE_TIP;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (isPersistedTerminalViewport(parsed)) return parsed;
  } catch {
    // A value that does not parse is not one this lib wrote; it holds no viewport.
  }
  return FOLLOWING_THE_TIP;
}

/** Persist one terminal's viewport, replacing any previous value. */
export function savePersistedViewport(
  sessionId: string,
  terminalId: string,
  viewport: PersistedTerminalViewport,
): void {
  if (typeof sessionStorage === "undefined") return;
  sessionStorage.setItem(
    persistedViewportStorageKey(sessionId, terminalId),
    JSON.stringify(viewport),
  );
}
