/**
 * A window's `debug` mask as the app debug tools see it (`#app-debug` n2). A mask a tool sets is
 * window-scoped and **not persisted**: it never touches `localStorage`, so a reload restores the
 * configured mask (config `debug:`, `?debug=`, or the per-browser override `debugMask.ts` keeps).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

/** Thrown for a mask naming a namespace outside `tddy:*`. */
export class ForeignNamespaceError extends Error {}

/** The only namespace prefix a tool may set. */
const TOOL_NAMESPACE_PREFIX = "tddy:";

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
  let running = options.configured();
  return {
    current: () => running,
    set(mask: string) {
      // Validated before anything changes, so a refused mask leaves the running mask and the
      // apply history alone.
      const foreign = mask
        .split(",")
        .find((namespace) => namespace !== "" && !namespace.startsWith(TOOL_NAMESPACE_PREFIX));
      if (foreign !== undefined) {
        throw new ForeignNamespaceError(
          `namespace ${foreign} is outside ${TOOL_NAMESPACE_PREFIX}*; a tool may set only ` +
            `${TOOL_NAMESPACE_PREFIX}* namespaces`,
        );
      }
      running = mask;
      options.apply(mask);
    },
    reset() {
      running = options.configured();
      options.apply(running);
    },
  };
}
