/**
 * One terminal, fed by a session's connection.
 *
 * This is the LiveKit terminal and the gRPC terminal merged. They rendered the same chrome
 * — `TerminalView`, `ConnectionTerminalChrome`, `TerminalConnectionStatusBar`, `ShortcutDrawer`,
 * `MobileTerminalKeyboard`, `TerminalFileDropZone`, `TerminalUploadButton` — and differed in two
 * things: how bytes arrived, and what each could do. Node 3 of the `optional-livekit` stack moved
 * the room, the identity and the token onto the `SessionConnection`, which left the first
 * difference with no cause; this component removes the second, because scrollback now follows the
 * {@link TerminalFeed} rather than the wire.
 *
 * It therefore imports no `livekit-client`, constructs no `Room` and mints no token. What it is
 * handed is a feed: bytes to render, bytes to send, and — where the connection can serve it —
 * history to page back through. A LiveKit-carried session has that history for the first time.
 *
 * The terminal's state — the parsed screen, the scrollback, the modes, the history page — lives in
 * a {@link TerminalModel} outside React (`terminalModelStore.ts`), which subscribes to the feed and
 * parses every frame into its engines with or without a view mounted. This component is that
 * model's *view*: it renders the panes only while it holds a `TerminalViewSlots` slot, attaches the
 * model's engines while it does, and lands the viewport where the last view left it. An owner that
 * keeps a terminal's state beyond this view hands it a `modelKey`; without one the component holds
 * a private model for its mount, as the feed subscription always did.
 *
 * Docs: `packages/tddy-terminal-web/docs/terminal-session.md`.
 * Feature: `docs/ft/web/web-terminal.md`, `docs/ft/web/terminal-replay-lazy-scroll.md`,
 * `docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md`.
 */

import React, { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { DEFAULT_TERMINAL_FONT_MAX, DEFAULT_TERMINAL_FONT_MIN } from "./lib/terminalZoom";
import {
  shouldShowVisibleTerminalStatusStrip,
  type TerminalConnectionStatus,
} from "./connection/terminalConnectionStatus";
import type { TerminalViewHandle } from "./terminal/types";
import { ConnectionTerminalChrome } from "./connection/ConnectionTerminalChrome";
import { TerminalConnectionStatusBar } from "./connection/TerminalConnectionStatusBar";
import { MobileTerminalKeyboard } from "./connection/MobileTerminalKeyboard";
import { TerminalUploadButton } from "./connection/TerminalUploadButton";
import { useIsMobile, useVisualViewport } from "tddy-ui-web";
import { dChrome, describeKey } from "./session/sessionDiagnostics";
import { PaneOverlays } from "./session/PaneOverlays";
import { TerminalProbes } from "./session/TerminalProbes";
import type { TerminalSessionProps } from "./session/types";
import { useFeedStream, useSessionEnded } from "./session/useFeedStream";
import { useHistoryDoubleBuffer } from "./session/useHistoryDoubleBuffer";
import { useTestWindowHooks } from "./session/useLivePaneGates";
import { useTerminalMirrors } from "./session/useTerminalMirrors";
import { useLiveViewportFollow } from "./session/useLiveViewportFollow";
import { TerminalSessionPanes } from "./session/TerminalSessionPanes";
import {
  useOwnedTerminalModel,
  useTerminalModelStore,
  terminalModelKey,
  terminalModelKeyParts,
  type TerminalModel,
  type TerminalModelKey,
} from "./model/terminalModelStore";
import {
  loadPersistedViewport,
  savePersistedViewport,
  type PersistedTerminalViewport,
} from "./lib/terminalViewportPersistence";
import { useTerminalViewSlot } from "./model/terminalViewSlots";

export { describeKey } from "./session/sessionDiagnostics";
export type { TerminalSessionProps } from "./session/types";
export { HISTORY_THEME, LIVE_SCROLLBACK } from "./model/terminalModelStore";
export { HISTORY_FILTER } from "./session/TerminalSessionPanes";

/** Serial distinguishing simultaneously mounted bare terminals, whose models are private. */
let privateTerminalSerial = 0;

export function TerminalSession(props: TerminalSessionProps) {
  // An owner that keeps the terminal's state beyond this view names the model; without one this
  // mount owns a private model, acquired with its feed and released when it unmounts.
  if (props.modelKey !== undefined) {
    return <ModelBackedTerminalSession {...props} modelKey={props.modelKey} />;
  }
  return <PrivatelyOwnedTerminalSession {...props} />;
}

/**
 * A bare `TerminalSession`: it owns its model for the mount, which is what keeps its stream's
 * lifetime where it was — the feed is closed when this component unmounts.
 */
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
  return <TerminalSessionView model={model} modelKey={modelKey} {...props} />;
}

/**
 * The view over one terminal model: the chrome, the two panes (live + history page) with the
 * model's engines attached — all of it rendered only while this terminal holds a view slot.
 */
function TerminalSessionView({
  model,
  modelKey,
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

  /**
   * The `sessionId`/`terminalId` pair the terminal's persisted viewport is stored under, and the
   * signal that there is one to store: a model-backed terminal whose owner named it with a real
   * pair. A bare terminal's model is private to its mount (`private\u0000…`, named here) — it
   * outlives nothing, so it persists nothing and restores nothing.
   */
  const persistenceKey = useMemo(() => {
    if (modelKey === undefined) return null;
    const parts = terminalModelKeyParts(modelKey);
    if (parts.terminalId.startsWith("private\u0000")) return null;
    return parts;
  }, [modelKey]);

  /**
   * The viewport a previous page lifetime persisted for this terminal, read once per view mount —
   * before the stream's first frame can land (the model subscribes to its feed in its owner's
   * effects, which run after this render). The history double buffer consumes it on the
   * (re)open it observes.
   */
  const [restoreViewport] = useState<PersistedTerminalViewport | null>(() =>
    persistenceKey === null
      ? null
      : loadPersistedViewport(persistenceKey.sessionId, persistenceKey.terminalId),
  );

  const {
    canScrollBack,
    view,
    loading,
    filled,
    restorePending,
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
    restoreViewport,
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

  // Losing the view: remember where the live viewport — and the history page's — was, so the next
  // one lands there. The model outlives the view, and so does the engine's viewport state this
  // reads.
  useEffect(() => {
    if (!granted) return;
    return () => {
      const top = model.live.viewportTop();
      model.rememberViewport(top >= model.live.scrollbackLength() ? "bottom" : top);
      const pageTop = model.page.viewportTop();
      model.rememberPageViewport(pageTop >= model.page.scrollbackLength() ? "bottom" : pageTop);
    };
  }, [granted, model]);

  /**
   * The viewer's position is persisted as they move: on every viewport move of either pane the
   * FOREGROUND pane's state is written (a background pane's programmatic scroll — the live output
   * streaming under a history reader — must not overwrite where the viewer is), and on every pane
   * swap. A write that would repeat the last one is skipped: the live pane's viewport advances
   * with every output chunk while it follows the tip, and the value it then holds never changes.
   * Writes are held while a restore is pending, so the remembered position survives a failed
   * attempt for the next reload.
   */
  const lastPersistedViewportRef = useRef("");
  const persistForegroundViewport = useCallback(() => {
    if (restorePending || persistenceKey === null) return;
    const handle = view === "live" ? termRef.current : olderTermRef.current;
    const scrollbar = handle?.getScrollbar?.();
    if (!scrollbar) return;
    const viewport: PersistedTerminalViewport = {
      pane: view,
      linesFromEnd: Math.max(0, scrollbar.total - scrollbar.len - scrollbar.offset),
    };
    const serialized = JSON.stringify(viewport);
    if (serialized === lastPersistedViewportRef.current) return;
    lastPersistedViewportRef.current = serialized;
    savePersistedViewport(persistenceKey.sessionId, persistenceKey.terminalId, viewport);
  }, [restorePending, persistenceKey, view]);

  // A pane swap moves the viewer between the panes: the position they now hold is the one to
  // persist ("Back to live" and "View history" land without a scroll event when the viewport did
  // not move).
  useEffect(() => {
    persistForegroundViewport();
  }, [view, persistForegroundViewport]);

  /**
   * The one path to the feed's input side — xterm.js's `onData`, the resize OSC and every affordance.
   *
   * `metered` is false for the terminal's own chatter. The resize OSC is not the operator's traffic:
   * the PTY bridge parses it out of the input stream and the shell never sees it, and a terminal
   * emits one the moment it is laid out. Counting it would have the inspector's I/O meter reading a
   * few dozen bytes for a session nobody has typed into, which is the opposite of what that number
   * is read for.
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

  /** Deliver dropped paths the way a native terminal does: as a paste, which xterm.js wraps in
   *  bracketed-paste markers when the program enabled them (Claude Code does, and attaches a pasted
   *  image path as an image) and which reaches {@link sendInput} through `onData`. */
  const pasteInput = (text: string) => termRef.current?.paste?.(text);

  // Expose text-insert and focus to the runtime (Files-tab click/tap route; focus-on-select). Refs
  // keep the registered functions current without re-registering every render.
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

  // The status the chrome reports. A caller that states none is not making a claim about the
  // connection — the feed exists, so bytes can flow — and the raw readout stays out of the layout.
  const status: TerminalConnectionStatus = connectionStatus ?? "connected";
  const showStatusStrip =
    connectionStatus !== undefined &&
    shouldShowVisibleTerminalStatusStrip({
      connectionOverlayEnabled: !!connectionOverlay,
      status,
    });
  const statusBarCompact = connectionChromePlacement === "none";

  // When both are present the terminal can upload; narrowing here removes the need for non-null
  // assertions at every use site (the props are optional for the non-session reuse).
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
          <TerminalSessionPanes
            model={model}
            fontSize={fontSize}
            minFontSize={minFontSize}
            maxFontSize={maxFontSize}
            terminalContainerMinHeightPx={terminalContainerMinHeightPx}
            fixedViewportGrid={fixedViewportGrid}
            sessionEnded={sessionEnded}
            debugLogging={debugLogging}
            preventFocusOnTap={keepsFocusOffTap}
            focusesOnReady={focusesOnReady}
            sessionToken={sessionToken}
            sessionId={sessionId}
            readsLocalPaths={readsLocalPaths}
            mobileShortcuts={mobileShortcuts}
            termRef={termRef}
            olderTermRef={olderTermRef}
            termReadyRef={termReadyRef}
            onLiveReady={() => {
              setLiveTerminalReady(true);
              refreshMirrors();
            }}
            onRefreshMirrors={refreshMirrors}
            onInput={(data) => {
              sendInput(data);
            }}
            onResized={(size) => {
              writeToFeed(`\x1b]resize;${size.cols};${size.rows}\x07`, false);
            }}
            pasteInput={pasteInput}
            sendInput={sendInput}
            view={view}
            canScrollBack={canScrollBack}
            loadEarlierVisible={loadEarlierVisible}
            startForwardFill={startForwardFill}
            viewHistoryVisible={viewHistoryVisible}
            viewHistory={viewHistory}
            backToLiveVisible={backToLiveVisible}
            backToLive={backToLive}
            liveScrolledUp={liveScrolledUp}
            jumpToLive={jumpToLive}
            onViewportMoved={persistForegroundViewport}
          />
        )}
        <PaneOverlays
          loading={loading}
          showError={status === "error" && !!connectionError}
          error={connectionError}
          sessionEnded={sessionEnded}
        />
      </div>
      {/* The keyboard affordance rides with the connection chrome where there is any — that bar is
          already above the canvas and holds the rest of the controls. Where there is none (the
          sessions screen, which shows connection state on its own overlay), it gets a strip of its
          own along the bottom, next to the thumb that reaches for it, rather than a bar of chrome
          the pane deliberately does without. */}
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
