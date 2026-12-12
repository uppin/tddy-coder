import React, { useCallback, useMemo, useRef, useState } from "react";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import { GrpcSessionTerminal } from "./GrpcSessionTerminal";
import { OwnedTerminalSession } from "./OwnedTerminalSession";
import { useSessionTerminalFeed } from "./useSessionTerminalFeed";
import { SessionTerminalTabs } from "./SessionTerminalTabs";
import { useConversationHostAttachment } from "./useConversationHostAttachment";
import { PaneFullscreenExit, TerminalControlLayer } from "./SessionPaneChrome";
import { SessionChildRuntime } from "./SessionChildRuntime";
import { AGENT_TERMINAL_ID, useSessionTerminals } from "./useSessionTerminals";
import { useTmuxSessions } from "./useTmuxSessions";
import { useChildSessions } from "./useChildSessions";
import { SessionConnectionOverlay } from "./SessionConnectionOverlay";
import { useTerminalControl, type Session } from "tddy-terminal-web";
import { useSessionPaneFullscreen } from "./useSessionPaneFullscreen";
import { useAgentTerminalFocus } from "./useAgentTerminalFocus";
import type { ByteDelta } from "./sessionRuntimeRegistry";
import type { SessionRuntimeProps, TerminalClient } from "./sessionRuntimeProps";
import { useConnectionStatus } from "./rpc/connections/useConnectionStatus";
import { useHasCapability } from "tddy-client-web";
import { sessionReadsLocalPaths } from "./lib/sessionReadsLocalPaths";
import type { TauriHostWindow } from "./rpc/daemonTransportFlavour";
import { cn, InlineError } from "tddy-ui-web";
import { useSelectedDaemon } from "tddy-client-web";

export type { SessionRuntimeProps } from "./sessionRuntimeProps";

/**
 * One attached session's runtime: a terminal tab bar (Agent + bash terminals) over a stack of
 * mounted terminal panes, plus this session's own terminal-control lease.
 *
 * Each runtime owns its `useTerminalControl` hook — and therefore its own `connected` lease state —
 * so switching focus between sessions can never leak one session's control token into another
 * session's terminal input (the root cause of the "terminal controlled by another screen" failures
 * on fast session change). Every terminal of the session (Agent + bash) shares that one lease.
 *
 * All of the session's terminals stay mounted simultaneously — the active one is CSS-visible, the
 * others are `display:none` but keep streaming — so switching tabs (or backgrounding the whole
 * session) never tears a terminal down. The focused runtime additionally carries the
 * `sessions-detail-terminal-container` marker and the `TerminalControlOverlay`.
 *
 * The tab strip's trailing ⛶ control puts the active pane into browser full screen (the pane stack
 * is the Fullscreen API target — see the comment at `paneStackRef`). Full screen is a view mode
 * only: nothing unmounts, so a terminal keeps its stream and its control lease across the
 * transition, and the grid re-fits itself through the terminal's own `ResizeObserver`.
 *
 * Feature: `docs/ft/web/session-terminal-tabs.md`, `docs/ft/web/session-drawer.md#fast-session-change`.
 */
export function SessionRuntime({
  runtime,
  focused,
  sessionToken,
  client,
  terminalClient,
  host = null,
  mobileShortcuts,
  onSessionRegisterInsert,
  onSessionDisconnect,
  onSessionBytes,
  sessions = [],
  agentConversations = [],
  activeAgentConversationId = null,
  onSelectAgentConversation,
  onCloseAgentConversation,
  conversationHost,
  hostsConversations = true,
}: SessionRuntimeProps) {
  // This session's own connection, and what it can carry. One terminal component renders either
  // way; what the capabilities decide is where its bytes come from — a session whose wire carries
  // tracks opens its terminal on the connection, one that carries only calls renders the direct
  // stream, which additionally accounts un-acknowledged input.
  const connection = runtime.connection ?? null;
  const carriesMedia = useHasCapability(connection, "media");

  // The connection's own status, sampled as it changes. It drives the handshake overlay for **every**
  // wire: the overlay used to be gated on `connected-livekit`, so a session its host served itself
  // — the configuration that works — showed no connection state at all.
  const connectionStatus = useConnectionStatus(connection);

  // The session-scoped `TerminalSessionService` client, which carries this session's terminal RPCs:
  // the connection routes to the session's own process where it has one, and to the host that
  // serves it where it does not — which is the daemon client, exactly what the gRPC branch used to
  // reach for by hand. The connection memoises it per service, so an unchanged route yields one
  // stable client identity: this callback is invoked inline while rendering, and consumers key
  // stream effects on the client. It is the terminal input's wire, and deliberately NOT the claim's:
  // the lease lives on the daemon that arbitrates the session's terminals (see below).
  const buildSessionTerminalClient = useCallback(
    (): TerminalClient | null => connection?.clientFor(TerminalSessionService) ?? null,
    [connection],
  );
  const sessionTerminalClient: TerminalClient | null = useMemo(
    () => buildSessionTerminalClient(),
    [buildSessionTerminalClient],
  );

  // The runtime owns its own control lease. The `Session` reference (sessionId + owning daemon
  // terminal client) is passed to `useTerminalControl`, which converts it into a `ConnectedSession`
  // (lease token in hand) once the auto-claim resolves — `connected` stays `null` until then, gating
  // `sendTerminalInput`. Both the auto-claim and the explicit "Claim terminal" steal-claim go
  // through that same owning-daemon client: it is the registry that arbitrates this session's
  // terminal input and feeds the lease watch, and a claim granted anywhere else would hand back a
  // token the arbitrating lease never issued — refused typing on a terminal this screen controls.
  const session: Session | null =
    terminalClient != null ? { sessionId: runtime.sessionId, client: terminalClient } : null;
  const { controlState, connected, claim: claimControl, claimError } = useTerminalControl(
    session,
    sessionToken,
  );

  // Whether the focused terminal shows another screen's lease: the panes stay mounted and visible
  // but greyed out, and the "Claim terminal" toast floats over them (see `TerminalControlOverlay`).
  // Input is gated regardless — until the claim resolves there is no lease token to send with — so
  // the grey-out is honest signalling, not the lock the old blocking overlay was.
  const controlledElsewhere = focused && terminalClient != null && !controlState.isController;

  const {
    terminals,
    activeTerminalId,
    setActive,
    open,
    close,
    dropEnded,
    error: terminalsError,
  } = useSessionTerminals({
    sessionId: runtime.sessionId,
    sessionToken,
    client: sessionTerminalClient,
    controlToken: connected?.controlToken,
  });

  // The host's tmux sessions, listed when the "+" menu opens.
  const tmux = useTmuxSessions({
    sessionId: runtime.sessionId,
    sessionToken,
    client: sessionTerminalClient,
  });

  // Spawned child conversations of this session (tagged with `orchestratorSessionId = this session`).
  // Each renders as a tab after the bash tabs; selecting one attaches that child and shows its pane.
  const childSessions = useChildSessions(runtime.sessionId, sessions);

  // This session's type, which decides what its "+" menu offers. A session the drawer's list does
  // not carry yet has no type here, so the tab strip offers the harnesses and the daemon refuses any
  // it does not run.
  const sessionEntry = sessions.find((s) => s.sessionId === runtime.sessionId);
  const sessionType = sessionEntry?.sessionType;
  const sandboxed = sessionEntry?.sandbox === true;
  const onTarget = sessionEntry?.target !== undefined;

  // Whether a file dropped from this machine onto the session's terminals is handed over by its
  // real path (an unconfined session on the daemon Tddy Desktop hosts) or uploaded (any other).
  const { servingInstanceId } = useSelectedDaemon();
  const readsLocalPaths = sessionReadsLocalPaths(
    window as TauriHostWindow,
    sessionEntry,
    servingInstanceId,
  );

  // The selected child conversation, or `null` when a terminal (Agent/bash) tab is active. Children
  // are attached lazily: a child's runtime pane is only mounted (and its `ConnectSession` fired)
  // once its tab has been selected, and it then stays mounted across further tab switches.
  const [activeChildSessionId, setActiveChildSessionId] = useState<string | null>(null);
  const [attachedChildIds, setAttachedChildIds] = useState<string[]>([]);

  const selectTerminal = useCallback(
    (id: string) => {
      setActiveChildSessionId(null);
      onSelectAgentConversation?.(null);
      setActive(id);
    },
    [setActive, onSelectAgentConversation],
  );

  const selectChild = useCallback(
    (sessionId: string) => {
      onSelectAgentConversation?.(null);
      setActiveChildSessionId(sessionId);
      setAttachedChildIds((prev) => (prev.includes(sessionId) ? prev : [...prev, sessionId]));
    },
    [onSelectAgentConversation],
  );

  const dropChild = useCallback((sessionId: string) => {
    setAttachedChildIds((prev) => prev.filter((id) => id !== sessionId));
    setActiveChildSessionId((prev) => (prev === sessionId ? null : prev));
  }, []);

  // Expose this session's Agent-terminal text-insert to the screen, keyed by session id, so the
  // inspector Files-tab click/tap route can reach the focused session's terminal.
  const registerInsertInput = useCallback(
    (insertInput: (text: string) => void) => {
      onSessionRegisterInsert?.(runtime.sessionId, insertInput);
    },
    [onSessionRegisterInsert, runtime.sessionId],
  );

  // Account the Agent terminal's byte traffic to this session's own id, so the inspector counters
  // tick per output chunk / input yield even while this runtime is backgrounded.
  const handleBytes = useCallback(
    (delta: ByteDelta) => {
      onSessionBytes?.(runtime.sessionId, delta);
    },
    [onSessionBytes, runtime.sessionId],
  );

  // The Agent pane, measured when its terminal opens so the daemon resizes the PTY before replaying.
  const agentPaneRef = useRef<HTMLDivElement>(null);

  // The Agent terminal of a session whose wire carries it, opened on the session's own connection.
  // A host-served session renders `GrpcSessionTerminal` instead, which builds its stream itself so
  // it can also account the daemon's input acks — there is nowhere on a `TerminalFrame` to carry
  // one, so a feed cannot express them (see the changeset).
  // Why the Agent terminal's last send did not reach the PTY, when its feed can say (see
  // `TerminalOptions.onInputDelivery`); the direct stream below keeps its own indicator.
  const [agentInputError, setAgentInputError] = useState<string | null>(null);
  const agentTerminalFeed = useSessionTerminalFeed({
    connection: carriesMedia ? connection : null,
    sessionToken,
    controlToken: () => connected?.controlToken ?? "",
    containerRef: agentPaneRef,
    onInputDelivery: setAgentInputError,
  });

  const agentPaneActive =
    activeChildSessionId === null &&
    activeAgentConversationId === null &&
    activeTerminalId === AGENT_TERMINAL_ID;

  // Which terminal is on screen — the focused session's, with a terminal tab active (no child or
  // agent conversation over the pane stack). That terminal takes a view slot in the page-wide
  // `TerminalViewSlots`; every other terminal of the session keeps its stream and its model, only
  // its view is gone.
  const terminalShown = (terminalId: string) =>
    focused && activeChildSessionId === null && activeAgentConversationId === null && activeTerminalId === terminalId;
  // The pane stack's full screen (see `useSessionPaneFullscreen`), and the Agent terminal's keyboard
  // focus, which a fullscreen transition can drop.
  const { paneStackRef, fullscreenActive, fullscreenOwned, toggleFullscreen } =
    useSessionPaneFullscreen(focused);
  useConversationHostAttachment(paneStackRef, conversationHost, hostsConversations);
  const { containerRef, registerAgentFocus } = useAgentTerminalFocus({
    focused,
    agentPaneActive,
    fullscreenActive,
  });

  // A terminal pane (Agent/bash) is visible only when its tab is active AND nothing else holds the
  // pane — a selected child or agent conversation overlays the terminal stack. While another screen
  // holds the control lease, the visible pane is greyed out rather than covered: the terminal stays
  // readable, and the claim toast above it carries the explanation.
  const paneClass = (terminalId: string) =>
    cn(
      "absolute inset-0 h-full w-full",
      activeChildSessionId === null &&
        activeAgentConversationId === null &&
        activeTerminalId === terminalId
        ? ""
        : "hidden",
      controlledElsewhere && "opacity-60 grayscale",
    );

  return (
    <div
      ref={containerRef}
      data-testid={`sessions-runtime-terminal-${runtime.sessionId}`}
      className={cn("absolute inset-0 flex h-full w-full flex-col", focused ? "" : "hidden")}
      aria-hidden={!focused}
    >
      <SessionTerminalTabs
        terminals={terminals}
        activeTerminalId={activeTerminalId}
        onSelect={selectTerminal}
        onOpen={open}
        tmux={tmux}
        sessionId={runtime.sessionId}
        onClose={close}
        sessionType={sessionType}
        sandboxed={sandboxed}
        onTarget={onTarget}
        childSessions={childSessions}
        activeChildSessionId={activeChildSessionId}
        onSelectChild={selectChild}
        agentConversations={agentConversations}
        activeAgentConversationId={activeAgentConversationId}
        onSelectAgentConversation={onSelectAgentConversation}
        onCloseAgentConversation={onCloseAgentConversation}
        fullscreenActive={fullscreenActive}
        onToggleFullscreen={toggleFullscreen}
      />
      <InlineError
        testId="sessions-terminal-error"
        message={terminalsError}
        className="flex-shrink-0 border-b border-border px-3 py-1 text-xs"
      />

      {/* The pane stack. Its `position` is stated inline as well as in the utility class because
          every pane below is positioned against it, and the terminal panes carry their own inline
          stacking (`terminal-live-pane` takes z-index 2) — a containing block that resolved
          anywhere else would let a pane cover the tab strip that switches it.
          It is also the Fullscreen API target (see `paneStackRef`), which is why it paints its own
          background: a transparent fullscreen element shows the UA's black backdrop through it. */}
      <div
        ref={paneStackRef}
        data-testid={`sessions-terminal-pane-stack-${runtime.sessionId}`}
        className="relative min-h-0 flex-1 bg-background"
        style={{ position: "relative" }}
      >
        {/* Agent pane — the reserved "main" terminal. A session whose connection carries tracks
            reads its bytes off that connection; one that carries only calls renders the direct
            terminal stream (terminalId ""). Both render the same terminal component. */}
        <div
          ref={agentPaneRef}
          data-testid={`sessions-terminal-pane-${AGENT_TERMINAL_ID}`}
          className={paneClass(AGENT_TERMINAL_ID)}
        >
          {carriesMedia && agentTerminalFeed && (
            <OwnedTerminalSession
              sessionId={runtime.sessionId}
              feed={agentTerminalFeed}
              shown={terminalShown(AGENT_TERMINAL_ID)}
              sessionToken={sessionToken}
              connectionChromePlacement="none"
              onRemoteSessionEnded={() => onSessionDisconnect?.(runtime.sessionId)}
              mobileShortcuts={focused && activeTerminalId === AGENT_TERMINAL_ID ? mobileShortcuts : undefined}
              onRegisterFocus={registerAgentFocus}
              onRegisterInsertInput={registerInsertInput}
              readsLocalPaths={readsLocalPaths}
              onBytes={handleBytes}
            />
          )}
          {carriesMedia && (
            <InlineError
              testId="terminal-input-error"
              message={agentInputError && `Input not delivered: ${agentInputError}`}
              className="pointer-events-none absolute bottom-2 left-2 z-10 max-w-[90%] rounded border border-destructive/40 bg-background/90 px-2 py-1 text-xs"
            />
          )}
          {connection && !carriesMedia && (
            <GrpcSessionTerminal
              sessionId={runtime.sessionId}
              sessionToken={sessionToken}
              client={sessionTerminalClient}
              connected={connected}
              shown={terminalShown(AGENT_TERMINAL_ID)}
              onDisconnect={() => onSessionDisconnect?.(runtime.sessionId)}
              mobileShortcuts={focused && activeTerminalId === AGENT_TERMINAL_ID ? mobileShortcuts : undefined}
              onRegisterInsertInput={registerInsertInput}
              readsLocalPaths={readsLocalPaths}
            />
          )}
        </div>

        {/* One mounted pane per bash terminal — kept alive whether focused or backgrounded. A bash
            terminal's output stream ending removes only its own tab (never the session). */}
        {terminals.map(({ terminalId: id }) => (
          <div key={id} data-testid={`sessions-terminal-pane-${id}`} className={paneClass(id)}>
            {sessionTerminalClient && (
              <GrpcSessionTerminal
                sessionId={runtime.sessionId}
                sessionToken={sessionToken}
                client={sessionTerminalClient}
                connected={connected}
                terminalId={id}
                shown={terminalShown(id)}
                readsLocalPaths={readsLocalPaths}
                onDisconnect={() => dropEnded(id)}
                mobileShortcuts={
                  focused && activeTerminalId === id ? mobileShortcuts : undefined
                }
              />
            )}
          </div>
        ))}

        {/* One mounted pane per attached child conversation — a nested runtime that attaches the
            child session over its own `ConnectSession` and renders the child's terminal. Visible
            only while its tab is active; kept mounted (streaming) once opened. */}
        {attachedChildIds.map((childId) => (
          <div
            key={childId}
            data-testid={`sessions-child-pane-${childId}`}
            className={cn(
              "absolute inset-0 h-full w-full",
              activeAgentConversationId === null && activeChildSessionId === childId
                ? ""
                : "hidden",
            )}
          >
            <SessionChildRuntime
              sessionId={childId}
              focused={focused && activeChildSessionId === childId}
              sessionToken={sessionToken}
              client={client}
              terminalClient={terminalClient}
              mobileShortcuts={mobileShortcuts}
              onSessionRegisterInsert={onSessionRegisterInsert}
              onSessionBytes={onSessionBytes}
              onDisconnect={dropChild}
              host={host}
              sessions={sessions}
            />
          </div>
        ))}

        {focused && (
          // The focused runtime carries the `sessions-detail-terminal-container` marker (existing
          // acceptance contract) and the terminal-control toast. The toast is only rendered when a
          // terminal-control client is available — without one the lease is not being managed, so
          // the terminal stays plain (no spurious "Claim terminal" CTA, no grey-out).
          <TerminalControlLayer
            testId="sessions-detail-terminal-container"
            overlay={
              terminalClient
                ? {
                    isController: controlState.isController,
                    holderScreenId: controlState.holderScreenId,
                    claimFailure: controlState.failure,
                    onClaim: claimControl,
                    claimError,
                  }
                : null
            }
          />
        )}

        {/* Connection overlay — covers the panes while the session's connection is still coming up,
            and surfaces a failure if it errors. Renders nothing once connected, so the panes become
            interactive. Driven by the connection itself, so every wire gets a real status: it used
            to be gated on the LiveKit path, leaving a session its host serves directly — a working
            configuration — with no connection state shown at all. */}
        {connection && <SessionConnectionOverlay status={connectionStatus.status} />}

        {fullscreenOwned && <PaneFullscreenExit onExit={toggleFullscreen} />}
      </div>
    </div>
  );
}
