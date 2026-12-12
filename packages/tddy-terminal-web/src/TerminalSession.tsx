/**
 * One terminal, fed by a session's connection — the LiveKit terminal and the gRPC terminal merged:
 * the same chrome, and a {@link TerminalFeed} for bytes in, bytes out and (where the connection can
 * serve it) history to page back through. It imports no `livekit-client`, constructs no `Room` and
 * mints no token.
 *
 * The terminal's state — the parsed screen, the scrollback, the modes, the history page — lives in
 * a {@link TerminalModel} outside React (`terminalModelStore.ts`), which subscribes to the feed and
 * parses every frame into its engines with or without a view mounted. This component is that
 * model's *view*: it renders the panes only while it holds a `TerminalViewSlots` slot, attaches the
 * model's engines while it does, and lands the viewport where the last view left it. An owner that
 * keeps a terminal's state beyond this view hands it a `modelKey`; without one the component holds
 * a private model for its mount, as the feed subscription always did.
 *
 * Docs: `packages/tddy-terminal-web/docs/terminal-session.md`; features `docs/ft/web/web-terminal.md`,
 * `docs/ft/web/terminal-replay-lazy-scroll.md`, `docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md`.
 */

import React, { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { DEFAULT_TERMINAL_FONT_MAX, DEFAULT_TERMINAL_FONT_MIN } from "./lib/terminalZoom";
import {
  shouldShowVisibleTerminalStatusStrip,
  type TerminalConnectionStatus,
} from "./connection/terminalConnectionStatus";
import { TerminalView } from "./TerminalView";
import type { TerminalViewHandle } from "./terminal/types";
import { ConnectionTerminalChrome } from "./connection/ConnectionTerminalChrome";
import { TerminalConnectionStatusBar } from "./connection/TerminalConnectionStatusBar";
import { MobileTerminalKeyboard } from "./connection/MobileTerminalKeyboard";
import { TerminalFileDropZone } from "./connection/TerminalFileDropZone";
import { TerminalUploadButton } from "./connection/TerminalUploadButton";
import { ShortcutDrawer } from "./connection/ShortcutDrawer";
import { useIsMobile, useVisualViewport } from "tddy-ui-web";
import { dChrome, dResize, dTerm, describeKey } from "./session/sessionDiagnostics";
import { affordanceBtnStyle } from "./session/paneStyles";
import { PaneOverlays } from "./session/PaneOverlays";
import { TerminalProbes } from "./session/TerminalProbes";
import type { TerminalSessionProps } from "./session/types";
import { useFeedStream, useSessionEnded } from "./session/useFeedStream";
import { useHistoryDoubleBuffer } from "./session/useHistoryDoubleBuffer";
import { useTestWindowHooks } from "./session/useLivePaneGates";
import { useTerminalMirrors } from "./session/useTerminalMirrors";
import { useLiveViewportFollow } from "./session/useLiveViewportFollow";
import { JumpToLivePill } from "./session/JumpToLivePill";
import {
  useOwnedTerminalModel,
  useTerminalModelStore,
  terminalModelKey,
  type TerminalModel,
  type TerminalModelKey,
} from "./model/terminalModelStore";
import { useTerminalViewSlot } from "./model/terminalViewSlots";

export { describeKey } from "./session/sessionDiagnostics";
export type { TerminalSessionProps } from "./session/types";
export { HISTORY_THEME, LIVE_SCROLLBACK } from "./model/terminalModelStore";

/**
 * The history view's desaturation filter, over the page terminal's own `HISTORY_THEME` scheme, so
 * replayed output never reads as the live terminal.
 */
export const HISTORY_FILTER = "grayscale(1) brightness(0.9)";
/** Serial distinguishing simultaneously mounted bare terminals, whose models are private. */
let privateTerminalSerial = 0;

export function TerminalSession(props: TerminalSessionProps) {
  // An owner keeping the terminal's state beyond this view names the model; without one, a private one.
  if (props.modelKey !== undefined) {
    return <ModelBackedTerminalSession {...props} modelKey={props.modelKey} />;
  }
  return <PrivatelyOwnedTerminalSession {...props} />;
}

/** A bare `TerminalSession`: it owns its model for the mount — the feed closes when it unmounts. */
function PrivatelyOwnedTerminalSession(props: TerminalSessionProps) {
  const { feed, sessionId } = props;
  const modelKey = useMemo(
    () => terminalModelKey(sessionId ?? "", `private\u0000${(privateTerminalSerial += 1)}`),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key is the mount's identity
    [sessionId],
  );
  useOwnedTerminalModel(modelKey, feed);
  return <ModelBackedTerminalSession {...props} modelKey={modelKey} />;
}

/** A terminal whose model lives in the store under `modelKey`, acquired there by its owner. */
function ModelBackedTerminalSession({ modelKey, ...props }: TerminalSessionProps & { modelKey: TerminalModelKey }) {
  const store = useTerminalModelStore();
  const subscribeToStore = useCallback((listener: () => void) => store.subscribe(listener), [store]);
  const model = useSyncExternalStore(subscribeToStore, () => store.get(modelKey));
  if (!model) return null;
  return <TerminalSessionView model={model} {...props} />;
}

/**
 * The view over one terminal model: the chrome, the two panes (live + history page) with the
 * model's engines attached — all of it rendered only while this terminal holds a view slot.
 */
function TerminalSessionView({
  model,
  shown = true,
  feed,
  sessionToken,
  sessionId,
  readsLocalPaths = false,
  connectionStatus,
  connectionError,
  connectionOverlay,
  connectionChromePlacement = "floating",
  fontSize = 14,
  minFontSize = DEFAULT_TERMINAL_FONT_MIN,
  maxFontSize = DEFAULT_TERMINAL_FONT_MAX,
  fixedViewportGrid,
  terminalContainerMinHeightPx,
  fullscreenTargetRef: fullscreenTargetRefProp,
  autoFocus,
  preventFocusOnTap,
  showMobileKeyboard,
  mobileShortcuts,
  onRegisterFocus,
  onRegisterInsertInput,
  onRemoteSessionEnded,
  onBytes,
  onOffsetUpdate,
  showBufferTextForTest = false,
  debugMode = false,
  debugLogging = false,
}: TerminalSessionProps & { model: TerminalModel }) {
  const log = debugLogging
    ? (...args: unknown[]) => console.log("[TerminalSession]", ...args)
    : () => {};

  const granted = useTerminalViewSlot(model.key, shown);

  const termRef = useRef<TerminalViewHandle>(null);
  const olderTermRef = useRef<TerminalViewHandle>(null);
  const internalFullscreenTargetRef = useRef<HTMLDivElement>(null);
  const fullscreenTargetRef = fullscreenTargetRefProp ?? internalFullscreenTargetRef;
  const termReadyRef = useRef(false);
  const streamedTextRef = useRef("");
  const [streamedByteCount, setStreamedByteCount] = useState(0);
  /** The live terminal is open and showing its buffer — the viewport-follow hook subscribes from then on. */
  const [liveTerminalReady, setLiveTerminalReady] = useState(false);

  const isMobile = useIsMobile();
  const { isKeyboardOpen } = useVisualViewport();
  const keyboardAffordanceShown = showMobileKeyboard ?? isMobile;
  const focusesOnReady = autoFocus ?? !isMobile;
  const keepsFocusOffTap = preventFocusOnTap ?? (isMobile && !isKeyboardOpen);

  const onBytesRef = useRef(onBytes);
  onBytesRef.current = onBytes;

  const { mirrors, refreshMirrors } = useTerminalMirrors({
    termRef,
    olderTermRef,
    streamedTextRef,
    showBufferTextForTest,
  });

  const { scrolledUp: liveScrolledUp, jumpToLive } = useLiveViewportFollow(termRef, liveTerminalReady);

  const {
    canScrollBack,
    view,
    loading,
    filled,
    noteLiveModeSwitches,
    startForwardFill,
    backToLive,
    viewHistory,
    loadEarlierVisible,
    viewHistoryVisible,
    backToLiveVisible,
  } = useHistoryDoubleBuffer({
    model,
    refreshMirrors,
  });

  const { sessionEnded, sessionEndedRef } = useSessionEnded(model, onRemoteSessionEnded);

  const { firstOutputReceived, rpcReceivedCount, rpcReceivedSample } = useFeedStream({
    model,
    debugMode,
    showBufferTextForTest,
    onOffsetUpdate,
    onBytesRef,
    termRef,
    termReadyRef,
    streamedTextRef,
    setStreamedByteCount,
    noteLiveModeSwitches,
  });

  // Losing the view: remember where the live viewport was, so the next one lands there.
  useEffect(() => {
    if (!granted) return;
    return () => {
      const top = model.live.viewportTop();
      model.rememberViewport(top >= model.live.scrollbackLength() ? "bottom" : top);
    };
  }, [granted, model]);

  /**
   * The one path to the feed's input side — xterm.js's `onData`, the resize OSC and every affordance.
   * `metered` is false for the terminal's own chatter: the resize OSC is not the operator's traffic
   * (the PTY bridge parses it out; a terminal emits one the moment it is laid out), and counting it
   * would have the I/O meter reading a few dozen bytes for a session nobody has typed into.
   */
  const writeToFeed = (data: string | Uint8Array, metered: boolean) => {
    // Nothing is reading the far end any more. Queueing bytes for a PTY that has exited is how a
    // terminal comes to look interactive over a session that ended.
    if (sessionEndedRef.current) return;
    const encoded = typeof data === "string" ? new TextEncoder().encode(data) : data;
    if (debugLogging) {
      console.log("[terminal→server]", describeKey(encoded), `(${encoded.length} bytes)`, Array.from(encoded));
    }
    if (metered) onBytesRef.current?.({ bytesOut: encoded.length });
    feed.stream.send(encoded);
  };

  /** Send what the operator produced — keystrokes, shortcuts. */
  const sendInput = (data: string | Uint8Array) => writeToFeed(data, true);

  /** Deliver dropped paths as a paste, which xterm.js wraps in bracketed-paste markers when the
   *  program enabled them (Claude Code does, and attaches a pasted image path as an image) and
   *  which reaches {@link sendInput} through `onData`. */
  const pasteInput = (text: string) => termRef.current?.paste?.(text);

  // Expose text-insert and focus to the runtime (Files-tab click/tap route; focus-on-select).
  const sendInputRef = useRef(sendInput);
  sendInputRef.current = sendInput;
  useEffect(() => {
    onRegisterInsertInput?.((text: string) => sendInputRef.current(text));
  }, [onRegisterInsertInput]);
  useEffect(() => {
    onRegisterFocus?.(() => {
      termRef.current?.focus();
    });
  }, [onRegisterFocus]);

  // FIXME: test-only hooks; remove if real wheel/keystroke drivers become available in Cypress.
  useTestWindowHooks(termRef, olderTermRef);

  // The status the chrome reports; a caller that states none claims nothing about the connection.
  const status: TerminalConnectionStatus = connectionStatus ?? "connected";
  const showStatusStrip =
    connectionStatus !== undefined &&
    shouldShowVisibleTerminalStatusStrip({
      connectionOverlayEnabled: !!connectionOverlay,
      status,
    });
  const statusBarCompact = connectionChromePlacement === "none";

  // Both set → the terminal can upload; narrowed here so the use sites need no non-null assertions.
  const uploadTarget = sessionToken && sessionId ? { sessionToken, sessionId } : null;

  const mobileKeyboardAffordance = keyboardAffordanceShown ? (
    <span className="inline-flex items-center gap-2">
      <MobileTerminalKeyboard onSend={sendInput} />
      {uploadTarget && (
        <TerminalUploadButton
          sessionToken={uploadTarget.sessionToken}
          sessionId={uploadTarget.sessionId}
          insertInput={sendInput}
        />
      )}
    </span>
  ) : null;

  dChrome("render chrome %o", {
    hasConnectionOverlay: !!connectionOverlay,
    statusBarCompact,
    keyboardAffordanceShown,
    status,
  });

  if (!granted) return null;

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
      preventFocusOnTap={keepsFocusOffTap}
      onReady={() => {
        termReadyRef.current = true;
        setLiveTerminalReady(true);
        refreshMirrors();
        if (focusesOnReady) termRef.current?.focus();
        // Land where the last view left the viewport — the live tip when it was following it.
        const remembered = model.viewport;
        if (remembered === "bottom") {
          termRef.current?.scrollToBottom?.();
        } else {
          termRef.current?.scrollToLine?.(remembered);
        }
      }}
      onData={(data) => {
        sendInput(data);
      }}
      onResize={(size) => {
        dResize(
          "OSC resize send cols=%d rows=%d fixedGrid=%o",
          size.cols,
          size.rows,
          fixedViewportGrid ?? null,
        );
        writeToFeed(`\x1b]resize;${size.cols};${size.rows}\x07`, false);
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
        refreshMirrors();
      }}
      onScroll={() => {
        refreshMirrors();
      }}
    />
  );

  const liveForeground = view === "live";

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        width: "100%",
        minWidth: 0,
        minHeight: 0,
        height: "100%",
      }}
    >
      {showStatusStrip ? (
        <div data-testid="livekit-status">{status}</div>
      ) : (
        <div data-testid="livekit-status" hidden aria-hidden="true">
          {status}
        </div>
      )}
      {connectionOverlay ? (
        <TerminalConnectionStatusBar className="border-b border-border bg-muted">
          <ConnectionTerminalChrome
            chromeLayout="statusBar"
            overlayStatus={status}
            buildId={connectionOverlay.buildId}
            onDisconnect={connectionOverlay.onDisconnect}
            onTerminate={connectionOverlay.onTerminate}
            fullscreenTargetRef={fullscreenTargetRef}
            statusBarShowFullscreen={!statusBarCompact}
            statusBarShowBuildId={!statusBarCompact}
            statusBarEndSlot={mobileKeyboardAffordance}
          />
        </TerminalConnectionStatusBar>
      ) : null}
      <div
        ref={internalFullscreenTargetRef}
        style={{ flex: 1, minHeight: 0, minWidth: 0, width: "100%", position: "relative" }}
      >
        {debugMode ? (
          <div data-testid="rpc-debug-panel">
            <div data-testid="rpc-received-count">{rpcReceivedCount}</div>
            <div
              data-testid="rpc-received-sample"
              style={{ fontSize: 10, fontFamily: "monospace", wordBreak: "break-all" }}
            >
              {rpcReceivedSample || "(waiting…)"}
            </div>
          </div>
        ) : (
          <>
            {/* Live pane: bounded normal-screen scrollback (LIVE_SCROLLBACK), so the wheel scrolls
                the live output natively while it streams; the alternate screen never adds to it.
                Foreground at the tip; mounted underneath while browsing history. */}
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
            {/* Page pane: scrollback > 0, holds the forward-filled older history. Background while
                being filled; swaps to the foreground once the fill completes. Hidden (not unmounted)
                so its scrollback survives across swaps. */}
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
        )}
        <PaneOverlays
          loading={loading}
          showError={status === "error" && !!connectionError}
          error={connectionError}
          sessionEnded={sessionEnded}
        />
      </div>
      {/* The keyboard affordance rides with the connection chrome where there is any; where there
          is none (the sessions screen, which shows connection state on its own overlay) it gets a
          strip of its own along the bottom rather than a bar of chrome the pane does without. */}
      {!connectionOverlay && mobileKeyboardAffordance ? (
        <div className="flex-shrink-0 flex items-center justify-center gap-2 border-t border-border bg-muted p-1">
          {mobileKeyboardAffordance}
        </div>
      ) : null}
      <TerminalProbes
        mirrors={mirrors}
        firstOutputReceived={firstOutputReceived}
        streamedByteCount={streamedByteCount}
        showBufferTextForTest={showBufferTextForTest}
      />
    </div>
  );
}
