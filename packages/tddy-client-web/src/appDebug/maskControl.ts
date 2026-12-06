/**
 * A window's `debug` mask as the app debug tools see it (`#app-debug` n2). A mask a tool sets is
 * window-scoped and **not persisted**: it never touches `localStorage`, so a reload restores the
 * configured mask (config `debug:`, `?debug=`, or the per-browser override `debugMask.ts` keeps).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

/** Thrown for a mask naming a namespace outside `tddy:*`. */
export class ForeignNamespaceError extends Error {}

export interface MaskControlOptions {
  /** The mask this page loaded with — what a reset restores. */
  readonly configured: () => string;
  /** Applies a mask to the `debug` package without persisting it. */
  readonly apply: (mask: string) => void;
}

export interface MaskControl {
  /** The mask the window runs now. */
  current(): string;
  /** Run `mask` until reload. Throws `ForeignNamespaceError` for a namespace outside `tddy:*`. */
  set(mask: string): void;
  /** Return to the configured mask. */
  reset(): void;
}

export function createMaskControl(options: MaskControlOptions): MaskControl {
  void options;
  // TODO(logs): implement
  throw new Error("TODO(logs): implement createMaskControl");
}
