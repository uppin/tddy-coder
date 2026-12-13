/**
 * The live/page pane pair of a `TerminalSession` and their affordances: the two `TerminalView`s —
 * the model's live engine and its older-history page engine attached — with the Load earlier /
 * View history / Back to live affordances, the Jump-to-live pill, the file drop zone, the mobile
 * shortcut drawer and the history scheme. Which pane is foreground follows the history double
 * buffer's `view`.
 *
 * Extracted from `TerminalSession.tsx` — the pane pair was the over-budget file's named seam — the
 * session's chrome around the panes stays there.
 *
 * Docs: `packages/tddy-terminal-web/docs/terminal-session.md`.
 */

import React, { type MutableRefObject, type RefObject } from "react";
import { TerminalView } from "../TerminalView";
import type { TerminalViewHandle } from "../terminal/types";
import { dResize } from "./sessionDiagnostics";
import { affordanceBtnStyle } from "./paneStyles";
import type { ToolShortcutDef } from "../lib/toolShortcuts";
import { TerminalFileDropZone } from "../connection/TerminalFileDropZone";
import { ShortcutDrawer } from "../connection/ShortcutDrawer";
import { JumpToLivePill } from "./JumpToLivePill";
import type { TerminalModel } from "../model/terminalModelStore";

/**
 * The history view's greyish color scheme's other half: the filter desaturates the replayed output's
 * own colors (SGR palette and truecolor alike), which a theme can't.
 */
export const HISTORY_FILTER = "grayscale(1) brightness(0.9)";

export interface TerminalSessionPanesProps {
  /** The terminal model whose engines these panes attach. */
  model: TerminalModel;
  fontSize: number;
  minFontSize: number;
  maxFontSize: number;
  /** Passed to the views — use `0` for fixed-height overlay panes. */
  terminalContainerMinHeightPx?: number;
  /** Fixed logical grid; font scales with the container. */
  fixedViewportGrid?: { cols: number; rows: number };
  sessionEnded: boolean;
  debugLogging: boolean;
  preventFocusOnTap: boolean;
  /** Focus the live terminal once it is ready (the mobile viewport does not). */
  focusesOnReady: boolean;
  sessionToken?: string;
  sessionId?: string;
  readsLocalPaths: boolean;
  mobileShortcuts?: ToolShortcutDef[];

  /** Refs the parent's mirrors, viewport-follow and input wiring read. */
  termRef: RefObject<TerminalViewHandle | null>;
  olderTermRef: RefObject<TerminalViewHandle | null>;
  termReadyRef: MutableRefObject<boolean>;
  /** The live terminal is showing its buffer; the parent tracks readiness and refreshes its mirrors. */
  onLiveReady: () => void;
  /** A pane's buffer changed (the page terminal opened or scrolled); the parent refreshes its mirrors. */
  onRefreshMirrors: () => void;
  /** Operator input from the live terminal (keystrokes, paste). */
  onInput: (data: string) => void;
  /** The live terminal reported its grid; the parent writes the resize OSC into the feed. */
  onResized: (size: { cols: number; rows: number }) => void;
  /** Dropped paths go in as a paste. */
  pasteInput: (text: string) => void;
  /** The operator's send (mobile keyboard, shortcut drawer). */
  sendInput: (data: string | Uint8Array) => void;

  // The history double-buffer's state, rendered into affordances.
  view: "live" | "page";
  canScrollBack: boolean;
  loadEarlierVisible: boolean;
  startForwardFill: () => Promise<void>;
  viewHistoryVisible: boolean;
  viewHistory: () => void;
  backToLiveVisible: boolean;
  backToLive: () => void;
  liveScrolledUp: boolean;
  jumpToLive: () => void;
  /** A pane's viewport moved (wheel, touch, output, or a landing scroll); the parent persists where the viewer is. */
  onViewportMoved: () => void;
}

export function TerminalSessionPanes({
  model,
  fontSize,
  minFontSize,
  maxFontSize,
  terminalContainerMinHeightPx,
  fixedViewportGrid,
  sessionEnded,
  debugLogging,
  preventFocusOnTap,
  focusesOnReady,
  sessionToken,
  sessionId,
  readsLocalPaths,
  mobileShortcuts,
  termRef,
  olderTermRef,
  termReadyRef,
  onLiveReady,
  onRefreshMirrors,
  onInput,
  onResized,
  pasteInput,
  sendInput,
  view,
  canScrollBack,
  loadEarlierVisible,
  startForwardFill,
  viewHistoryVisible,
  viewHistory,
  backToLiveVisible,
  backToLive,
  liveScrolledUp,
  jumpToLive,
  onViewportMoved,
}: TerminalSessionPanesProps) {
  // When both are present the terminal can upload; narrowed here so the use sites need no non-null
  // assertions (the props are optional for the non-session reuse).
  const uploadTarget = sessionToken && sessionId ? { sessionToken, sessionId } : null;

  const terminal = (
    <TerminalView
      ref={termRef}
      engine={model.live}
      fontSize={fontSize}
      minFontSize={minFontSize}
      maxFontSize={maxFontSize}
      containerMinHeightPx={terminalContainerMinHeightPx}
      fixedViewportGrid={fixedViewportGrid}
      sessionActive={!sessionEnded}
      debugLogging={debugLogging}
      preventFocusOnTap={preventFocusOnTap}
      onReady={() => {
        termReadyRef.current = true;
        onLiveReady();
        if (focusesOnReady) {          termRef.current?.focus();
        }
        // Land where the last view left the viewport — the live tip when it was following it.
        const remembered = model.viewport;
        if (remembered === "bottom") {
          termRef.current?.scrollToBottom?.();
        } else {
          termRef.current?.scrollToLine?.(remembered);
        }
      }}
      onScroll={() => {
        onRefreshMirrors();
        onViewportMoved();
      }}
      onData={(data) => {
        onInput(data);
      }}
      onResize={(size) => {
        dResize(
          "OSC resize send cols=%d rows=%d fixedGrid=%o",
          size.cols,
          size.rows,
          fixedViewportGrid ?? null,
        );
        onResized(size);
      }}
    />
  );

  const olderTerminal = (
    <TerminalView
      ref={olderTermRef}
      engine={model.page}
      fontSize={fontSize}
      minFontSize={minFontSize}
      maxFontSize={maxFontSize}
      testId="terminal-older"
      preventFocusOnTap
      onReady={() => {
        onRefreshMirrors();
        // Land where the last view left the page viewport — its bottom when it was following the
        // page's newest end — symmetric with the live terminal's ready landing.
        const remembered = model.pageViewport;
        if (remembered === "bottom") {
          olderTermRef.current?.scrollToBottom?.();
        } else {
          olderTermRef.current?.scrollToLine?.(remembered);
        }
      }}
      onScroll={() => {
        onRefreshMirrors();
        onViewportMoved();
      }}
    />
  );

  const liveForeground = view === "live";

  return (
    <>
      {/* Live pane: bounded normal-screen scrollback (LIVE_SCROLLBACK), so the wheel scrolls the
          live output natively while it keeps streaming in; the alternate screen never adds to it.
          Foreground at the tip; stays mounted underneath while browsing history. */}
      <div
        data-testid="terminal-live-pane"
        data-foreground={liveForeground ? "true" : "false"}
        style={{
          position: "absolute",
          inset: 0,
          zIndex: liveForeground ? 2 : 1,
          visibility: liveForeground ? "visible" : "hidden",
          pointerEvents: liveForeground ? "auto" : "none",
        }}
      >
        {loadEarlierVisible ? (
          <button
            type="button"
            data-testid="load-earlier-history"
            onClick={() => {
              void startForwardFill();
            }}
            style={affordanceBtnStyle}
          >
            Load earlier output
          </button>
        ) : null}
        {viewHistoryVisible ? (
          <button
            type="button"
            data-testid="view-history"
            onClick={viewHistory}
            style={affordanceBtnStyle}
          >
            View history
          </button>
        ) : null}
        {uploadTarget ? (
          <TerminalFileDropZone
            sessionToken={uploadTarget.sessionToken}
            sessionId={uploadTarget.sessionId}
            insertInput={pasteInput}
            readsLocalPaths={readsLocalPaths}
          >
            {terminal}
          </TerminalFileDropZone>
        ) : (
          terminal
        )}
        <JumpToLivePill visible={liveScrolledUp} onJump={jumpToLive} />
        {mobileShortcuts && mobileShortcuts.length > 0 && (
          <ShortcutDrawer shortcuts={mobileShortcuts} onSend={sendInput} />
        )}
      </div>
      {/* Page pane: scrollback > 0, holds the forward-filled older history. Background (hidden)
          while being filled; swaps to the foreground once the fill completes. Hidden entirely
          (not unmounted) so its scrollback survives across swaps. */}
      {canScrollBack ? (
        <div
          data-testid="terminal-page-pane"
          data-foreground={!liveForeground ? "true" : "false"}
          data-color-scheme="history"
          style={{
            position: "absolute",
            inset: 0,
            zIndex: liveForeground ? 1 : 2,
            visibility: liveForeground ? "hidden" : "visible",
            pointerEvents: liveForeground ? "none" : "auto",
            filter: HISTORY_FILTER,
          }}
        >
          {backToLiveVisible ? (
            <button
              type="button"
              data-testid="back-to-live"
              onClick={backToLive}
              style={affordanceBtnStyle}
            >
              Back to live
            </button>
          ) : null}
          {olderTerminal}
        </div>
      ) : null}
    </>
  );
}
