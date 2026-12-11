/**
 * "Jump to live ↓": shown on the live pane while its viewport is scrolled up into the scrollback,
 * so output that keeps arriving below is one click away. Clicking it returns to the bottom.
 *
 * Docs: packages/tddy-terminal-web/docs/terminal-session.md
 */
import type React from "react";

export interface JumpToLivePillProps {
  /** Whether the live viewport is above the bottom. */
  readonly visible: boolean;
  /** Return the live viewport to the bottom. */
  readonly onJump: () => void;
}

export const JUMP_TO_LIVE_TEST_ID = "jump-to-live";

/** Bottom-right of the live pane, above the canvas: panes state their stacking inline (the pane
 *  stacking note in docs/terminal-session.md), and the other affordances in this pane sit at `zIndex: 5`. */
const pillStyle: React.CSSProperties = {
  position: "absolute",
  bottom: 8,
  right: 8,
  zIndex: 5,
  fontSize: 12,
  padding: "3px 12px",
  background: "var(--muted, #2a2b3d)",
  color: "var(--muted-foreground, #a9b1d6)",
  border: "1px solid var(--border, #333)",
  borderRadius: 9999,
  cursor: "pointer",
};

export function JumpToLivePill({ visible, onJump }: JumpToLivePillProps) {
  if (!visible) return null;
  return (
    <button type="button" data-testid={JUMP_TO_LIVE_TEST_ID} onClick={onJump} style={pillStyle}>
      Jump to live ↓
    </button>
  );
}
