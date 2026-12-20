import React, { useCallback, useMemo, useRef, useState } from "react";
import { create } from "@bufbuild/protobuf";
import type { Client } from "@connectrpc/connect";
import { SessionService, SessionEntrySchema } from "tddy-client-web/gen/session_pb";
import { useHostPresence } from "tddy-client-web";
import { UploadProgressProvider } from "tddy-terminal-web";
import { requestSessionsRefresh } from "./lib/sessionsRefreshBridge";
import { sessionNotificationRegistry } from "./lib/sessionNotificationRegistry";
import { useSessionNotifications } from "./rpc/useSessionNotifications";
import { ResumeRetryNotice } from "./ResumeRetryNotice";
import { useAuth } from "tddy-client-web";
import { hostNotConnected } from "tddy-client-web";
import { TooltipProvider, detectIsMobile, useIsMobile } from "tddy-ui-web";
import { SessionDrawer } from "./SessionDrawer";
import { SessionMainPane } from "./SessionMainPane";
import { SessionHostStatsFooter } from "./SessionHostStatsFooter";
import { useSessionAttachment } from "./useSessionAttachment";
import { SessionShell } from "./sessionShell";
import {
  parseSessionsProjectNew,
  parseSessionsProjectSettings,
  sessionsDrawerPathForSession,
  sessionsDrawerPathForStart,
  sessionsProjectNewPath,
  sessionsProjectSettingsPath,
  SESSIONS_DRAWER_ROUTE,
  SESSIONS_NEW_ROUTE,
} from "tddy-client-web";
import type { SessionStart } from "./sessionStarts";
import { useNavigationPort } from "tddy-client-web";
import { ActiveTabMemoryProvider } from "./lib/ActiveTabMemory";
import type { WorkQueueSummary } from "tddy-client-web/gen/work_queue_pb";
import { resolveShortcutsForSession } from "tddy-terminal-web";
import { AGENT_CLI_LAUNCH, knownSessionLaunch } from "tddy-session-create-web";
import { registerSessionTypeOptions, sessionTypeOptions } from "tddy-session-create-web";
import { useSelectableAgents } from "tddy-session-create-web";
import { HandedOffStartsProvider, StartPassphrasePrompt, type HandedOff } from "tddy-session-create-web";
import type { CreateSessionInitialValues } from "tddy-session-create-web";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { defaultInspectorTab } from "./defaultInspectorTab";
import { useSessionsDrawerInspector } from "./useSessionsDrawerInspector";
import { useSessionsDrawerClients } from "./useSessionsDrawerClients";
import { useProjectHomeSetup } from "./useProjectHomeSetup";
import { useSessionsDrawerAttachClaims } from "./useSessionsDrawerAttachClaims";
import { useSessionsDrawerProjects } from "./useSessionsDrawerProjects";
import { useSessionsDrawerProjectHomes } from "./useSessionsDrawerProjectHomes";
import { useEnsureProjectHome } from "./useEnsureProjectHome";
import { useSessionReactivation, type EnsureHome } from "./useSessionReactivation";
import { useSessionsDrawerRuntimeRegistry } from "./useSessionsDrawerRuntimeRegistry";
import { useSessionsDrawerSessionList } from "./useSessionsDrawerSessionList";
import { useDismissSessionStart } from "./useDismissSessionStart";
import { useSessionsDrawerRuntimeAttachment } from "./useSessionsDrawerRuntimeAttachment";
import { useSessionsDrawerOwningHost } from "./useSessionsDrawerOwningHost";
import { useSessionsDrawerActivation } from "./useSessionsDrawerActivation";
import { useSessionsDrawerDeleteSelection } from "./useSessionsDrawerDeleteSelection";
import { useSessionCloses } from "./useSessionCloses";
import { CloseSessionDialog } from "./CloseSessionDialog";
import { SessionsDrawerOpenListButton, SessionsDrawerUnknownSession } from "./SessionsDrawerScreenParts";
import { useSessionsDrawerPaneActions } from "./useSessionsDrawerPaneActions";
import { SessionsDrawerDetailPane, SessionTypeOptionsRegistrar } from "./SessionsDrawerDetailPane";
import { useSessionsDrawerScreenActions } from "./useSessionsDrawerScreenActions";
import { useResumedSessionLiveness } from "./useResumedSessionLiveness";
import { sessionPaneClients } from "./sessionPaneClients";
import { withoutDeletedProjectsSessions } from "./utils/sessionProjectGroups";
import {
  SessionsDrawerLoadNotices,
  SessionsDrawerPaneError,
  SessionsDrawerResumeNotice,
  SessionsDrawerStartNotice,
  sessionsDrawerListNotices,
} from "./SessionsDrawerNotices";
import { useHostConnector, useHostLabel, useSelectedDaemon } from "tddy-client-web";

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

export function SessionsDrawerScreen({
  // Optional so isolated component tests can mount the screen without a router; production
  // (index.tsx) always wires the hash-router navigate.
  onNavigate = () => {},
}: {
  onNavigate?: (path: string) => void;
}) {
  const { sessionToken: authSessionToken, user } = useAuth();
  const sessionToken = authSessionToken ?? "";
  // The signed-in user's login. An agent-conversation tab needs it to cancel when it is closed; the
  // daemon attributes the cancel itself. `null` when no one is signed in: the cancel is refused.
  const callerLogin = user?.login ? user.login : null;

  const drawerClients = useSessionsDrawerClients();
  const { client, projectClient, catalogClient } = drawerClients;

  // One daemon-level notification feed for the whole drawer, however many rows it has (NFR1). The
  // dots are written into `sessionNotificationRegistry`, which each row reads for itself; what comes
  // back is only whether the feed is still live, shown above the drawer when it is not.
  const { error: notificationsError } = useSessionNotifications();

  const { selectedInstanceId } = useSelectedDaemon();
  // The common room, asked for by name rather than taken off the shared context. Three things in
  // this screen want it and all three are presence: the cross-host session roster below, the
  // session-client stand-in in tests, and the terminal panes' own participant reads. A host reached
  // over a wire with no roster yields `null`, and each of those already handles its absence.
  const room = useHostPresence(selectedInstanceId);
  // Address any daemon's SessionService directly. Used to connect to a cross-host row's owning
  // daemon at click time, when the owner is known but the selected session (and thus `activeClient`)
  // hasn't updated yet — a host named that late cannot have a hook of its own, so it is resolved
  // through the connection registry rather than by `useDaemonClientFor`.
  const connectHost = useHostConnector();
  const clientForHost = useCallback(
    (instanceId: string): Client<typeof SessionService> | null =>
      connectHost(instanceId)?.clientFor(SessionService) ?? null,
    [connectHost],
  );

  const {
    location,
    navigate: navigateRaw,
    setParams,
    selectedSessionId,
    mode,
    inspectorTabParam,
    inspectorState,
    applyInspectorState,
    handleInspectorToggle,
    handleInspectorClose,
    handleInspectorExpand,
    handleInspectorRestore,
  } = useSessionsDrawerInspector();

  const claims = useSessionsDrawerAttachClaims();
  const {
    attachClaimRef,
    settleAttach,
    scheduleAttachRetry,
    cancelAttachRetry,
    listGenerationRef,
    awaitingCreatedSessionIdRef,
    unknownSession,
    setUnknownSession,
  } = claims;

  const {
    projects,
    deletedProjectIds,
    error: projectsError,
    reload: reloadProjects,
  } = useSessionsDrawerProjects(projectClient, sessionToken);
  // Main is per host: the pinned entries and the setup pane read the selected host's rows, the host
  // the ensure below targets.
  const { homes: projectHomes } = useSessionsDrawerProjectHomes(projects, selectedInstanceId);
  const projectHomeSetup = useProjectHomeSetup();
  const setup = projectHomeSetup.setup;
  const navigationPort = useNavigationPort();
  // In-app navigation away from a settings route drops its `?host=`: that host was the pane's,
  // and keeping it would make the next screen act on the pane's host (changeset hazard).
  const navigate = useCallback(
    (path: string) => {
      const settings = parseSessionsProjectSettings(location);
      if (settings?.host) {
        const params: Record<string, string> = { ...location.params };
        delete params.host;
        navigationPort.navigate({ path, params });
      } else {
        navigateRaw(path);
      }
    },
    [location, navigateRaw, navigationPort],
  );
  // The stack view's address: the route carries project and stack, the owning host comes from the
  // drawer's `ListProjectWorkQueues` row — resolved here by listing the route's project, unless the
  // row that was clicked already handed its address over.
  // Default closed on mobile (the open 280px panel would cover the main pane);
  // open on desktop.
  const [sessionListOpen, setSessionListOpen] = useState(() => !detectIsMobile());
  const isMobile = useIsMobile();

  const attachmentControls = useSessionAttachment();
  const { state: attachment, hint: attachmentHint, connectSession, restore: restoreAttachment, reset: resetAttachment } =
    attachmentControls;

  const connectedSessionId =
    attachment.status === "connected" ? attachment.connection.sessionId : null;
  const {
    runtimeRegistry,
    runtimes,
    buildSessionExecToolClient,
    buildSessionActivityClient,
    onSessionRegisterInsert,
    onSessionBytes,
    handleInsertPathIntoTerminal,
  } = useSessionsDrawerRuntimeRegistry(connectedSessionId);

  const {
    crossHostSessionsVisible,
    sortedSessions,
    listLoadError,
    addOptimisticSession,
    sessionMetadataBySessionId,
    selectedSession,
    listGeneration,
    drawerSessions,
    manualRefresh,
    starts,
    addOptimisticStart,
    removeStart,
  } = useSessionsDrawerSessionList({
    client,
    sessionToken,
    room,
    selectedInstanceId,
    selectedSessionId,
    listGenerationRef,
  });
  const dismissStart = useDismissSessionStart(sessionToken);

  // A soft-deleted project's sessions stay on disk but leave the list — not moved to **Other** —
  // and so cannot be picked for a bulk delete either. The main pane keeps the raw list.
  const listedSessions = useMemo(
    () => withoutDeletedProjectsSessions(drawerSessions, deletedProjectIds),
    [drawerSessions, deletedProjectIds],
  );
  const selectableSessions = useMemo(
    () => withoutDeletedProjectsSessions(sortedSessions, deletedProjectIds),
    [sortedSessions, deletedProjectIds],
  );

  const { onSessionDisconnect, selectedTraffic } = useSessionsDrawerRuntimeAttachment({
    attachment,
    attachmentHint,
    resetAttachment,
    connectedSessionId,
    runtimeRegistry,
    runtimes,
    sortedSessions,
    selectedSession,
    attachClaimRef,
    scheduleAttachRetry,
    cancelAttachRetry,
  });

  const owningHost = useSessionsDrawerOwningHost(selectedSession, selectedInstanceId);
  const { activeClient, activeHost } = owningHost;

  // A daemon instance id as a host is named in text (see `rpc/hostLabel`) — the owning-host badge on
  // cross-host rows, and every "not connected" this screen says.
  const hostLabelForInstance = useHostLabel();

  // A successful resume reads the session as live until the listing says so (the pane only).
  const { liveSelectedSession, markSessionResumed } = useResumedSessionLiveness(sortedSessions, selectedSession);

  const { paneError, resuming, reportAttachFailure, handleResume, resume, reactivate, resumeRetry, handleDelete, handleTerminate, terminatingSessionId } =
    useSessionsDrawerPaneActions({
      selectedSession,
      selectedSessionId,
      selectedInstanceId,
      attachment: attachmentControls,
      activeHost,
      activeClient,
      sessionToken,
      attachClaimRef,
      listGeneration,
      onResumed: markSessionResumed,
    });

  // Key-press shortcuts for the connected session's tool (shown as the mobile overlay).
  const mobileShortcuts = useMemo(
    () =>
      resolveShortcutsForSession(
        knownSessionLaunch(selectedSession?.sessionType) === AGENT_CLI_LAUNCH,
        selectedSession?.tool ?? "",
      ),
    [selectedSession],
  );
  useSessionsDrawerActivation({
    claims,
    location,
    setParams,
    selectedSessionId,
    inspectorTabParam,
    inspectorState,
    applyInspectorState,
    sortedSessions,
    selectedSession,
    listGeneration,
    runtimeRegistry,
    attachment,
    connectSession,
    restoreAttachment,
    resetAttachment,
    connectHost,
    selectedInstanceId,
    sessionToken,
    hostLabelForInstance,
    reportAttachFailure,
  });

  // Selecting a session is a navigation plus one acknowledgement — the activation effect above does
  // the inspector and attachment work, so Back and a pasted link get the same treatment for
  // everything that decides what the screen shows.
  const handleSelectSession = (sessionId: string) => {
    // The exception is the row's own indicator: clicking a row is the operator *deciding* to look at
    // what that session had to say, so its outstanding notifications settle here (FR6). It sits on
    // the click rather than in the activation effect deliberately — a reload or a Back onto a
    // session the operator is not reading should not silently clear a dot they never saw. Only the
    // notification-driven half clears: a `pending_elicitation` is an unanswered gate and keeps its
    // yellow until it is actually answered (see `sessionIndicatorFor`).
    sessionNotificationRegistry.markSeen(sessionId, Date.now());
    // On mobile the list is a full-screen overlay — close it so the terminal is visible.
    if (isMobile) setSessionListOpen(false);
    navigate(sessionsDrawerPathForSession(sessionId));
  };

  const {
    selectedForDelete,
    selectionMode,
    toggleSelectForDelete,
    enterSelectionMode,
    exitSelectionMode,
    toggleSelectAll,
    handleBulkDelete,
    bulkDeleteFailures,
  } = useSessionsDrawerDeleteSelection({
    sortedSessions: selectableSessions,
    selectedInstanceId,
    clientForHost,
    sessionToken,
    hostLabelForInstance,
    onSessionDeleted: (sessionId) => {
      // What the single-row delete does on success: the pane stops holding a session that is gone.
      if (sessionId === selectedSessionId) resetAttachment();
    },
  });

  // Closing a session from its row: each close is routed to the session's owning host and runs on
  // its own, so the drawer is never blocked by one.
  const sessionCloses = useSessionCloses({
    sessions: listedSessions,
    selectedInstanceId,
    clientForHost,
    sessionToken,
    hostLabelForInstance,
  });

  const {
    handleUnknownHome,
    handleCreateSession,
    handleNewOrchestrator,
    handleOpenProjectStack,
    handleChildSessionStarted,
    handleCancelCreate,
    handleSessionCreated,
    openProjectHomeSetup,
    handleOpenProjectSettings,
    closeSettings,
    ensureProjectHome,
    startProjectHome,
  } = useSessionsDrawerScreenActions({
    navigate,
    isMobile,
    setSessionListOpen,
    setUnknownSession,
    addOptimisticSession,
    selectedInstanceId,
    connectHost,
    connectSession,
    settleAttach,
    awaitingCreatedSessionIdRef,
    reportAttachFailure,
    hostLabelForInstance,
    projectHomeSetup,
    navigationPort,
    client,
    sessionToken,
    handleSelectSession,
    reloadProjects,
  });

  // The selection's own reactivation (`#live-truth` 5/5): a was-live selection streams one resume,
  // a disconnected one one re-attach-only — cancelled by the next selection, its progress and
  // errors in the Resume toast. The project main entry's click ensures its main through the same
  // toast, with the entry selecting main before the ensure streams.
  const ensureHome: EnsureHome = (projectId, onProgress, signal) =>
    ensureProjectHome(projectId, selectedInstanceId ?? "", { onProgress, signal });
  const { reactivation, retry: retryReactivation, startEnsure } = useSessionReactivation(
    selectedSession,
    reactivate,
    ensureHome,
  );

  // The New-session modal's screen-side state (n34): the route it opened over (Close returns
  // there), the values its **More options** hands the New-session form, and what its start says
  // after it left — a Shell start whose tab failed to open.
  const newSessionReturnRef = useRef<{ path: string; params: Record<string, string> } | null>(null);
  const [createNotice, setCreateNotice] = useState<string | null>(null);
  const [createInitialValues, setCreateInitialValues] = useState<CreateSessionInitialValues | null>(null);
  const openNewSessionModal = (projectId: string) => {
    newSessionReturnRef.current = { path: location.path, params: { ...location.params } };
    setCreateNotice(null);
    handleNewOrchestrator(projectId);
  };
  const closeNewSessionModal = () => {
    const back = newSessionReturnRef.current;
    newSessionReturnRef.current = null;
    setCreateNotice(null);
    if (back) navigationPort.navigate({ path: back.path, params: back.params });
    else navigate(SESSIONS_DRAWER_ROUTE);
  };
  // A start the modal handed off (`#start-tab` 7/8): its row appears at once and its Progress tab
  // opens; the hand-off store keeps reading it, and a retry there hands off the same way.
  const handleHandedOff = (handedOff: HandedOff) => {
    newSessionReturnRef.current = null;
    setCreateInitialValues(null);
    addOptimisticStart({
      taskId: handedOff.taskId,
      daemonInstanceId: handedOff.daemonInstanceId,
      projectId: handedOff.projectId,
      label: handedOff.label,
      state: "running",
      latestLine: "",
      error: "",
      sessionId: "",
      startedUnixMs: Date.now(),
    });
    const full = sessionsDrawerPathForStart(handedOff.taskId, handedOff.daemonInstanceId);
    const queryAt = full.indexOf("?");
    navigationPort.navigate({
      path: queryAt === -1 ? full : full.slice(0, queryAt),
      params: { host: handedOff.daemonInstanceId },
    });
  };
  const handleNotice = (notice: string) => setCreateNotice(notice);
  const handleNewSessionMoreOptions = (values: CreateSessionInitialValues) => {
    newSessionReturnRef.current = null;
    setCreateInitialValues(values);
    navigate(SESSIONS_NEW_ROUTE);
  };
  const handleCancelCreateAndClear = () => {
    setCreateInitialValues(null);
    handleCancelCreate();
  };
  const handleOpenStart = (start: SessionStart) => {
    if (isMobile) setSessionListOpen(false);
    const full = sessionsDrawerPathForStart(start.taskId, start.daemonInstanceId);
    const queryAt = full.indexOf("?");
    navigationPort.navigate({
      path: queryAt === -1 ? full : full.slice(0, queryAt),
      params: { host: start.daemonInstanceId },
    });
  };
  const handleStartReady = (sessionId: string, host: string) => {
    handleSessionCreated(sessionId, host, { replace: true, keepListOpen: true });
  };
  const handleStartDismissed = () => {
    navigate(SESSIONS_DRAWER_ROUTE);
  };

  return (
    <HandedOffStartsProvider>
    <ActiveTabMemoryProvider>
    <UploadProgressProvider>
    <TooltipProvider delayDuration={0}>
      {catalogClient && (
        <SessionTypeOptionsRegistrar
          catalogClient={catalogClient}
          instanceId={selectedInstanceId ?? ""}
        />
      )}
      {/* 100dvh (via AppShell fullbleed): on mobile 100vh includes the area behind the browser
          chrome, which would push the bottom keyboard bar off the visible screen. */}
      <SessionShell
        variant="fullbleed"
        title="Sessions"
        onNavigate={onNavigate}
        dataTestId="sessions-drawer-screen"
        requiresHost
      >
        <SessionsDrawerLoadNotices projectsError={projectsError} notificationsError={notificationsError} />
        <div className="flex flex-1 min-h-0 overflow-hidden relative">
          {isMobile && !sessionListOpen && (
            <SessionsDrawerOpenListButton onOpen={() => setSessionListOpen(true)} />
          )}
          <SessionDrawer
            sessions={listedSessions}
            selectedSessionId={selectedSessionId}
            onSelectSession={handleSelectSession}
            onCreateSession={handleCreateSession}
            isOpen={sessionListOpen}
            onClose={() => setSessionListOpen(false)}
            onOpen={() => setSessionListOpen(true)}
            isMobile={isMobile}
            selectedInstanceId={selectedInstanceId ?? ""}
            crossHostSessionsVisible={crossHostSessionsVisible}
            hostLabelForInstance={hostLabelForInstance}
            sessionMetadataBySessionId={sessionMetadataBySessionId}
            selectedForDelete={selectedForDelete}
            selectionMode={selectionMode}
            onToggleSelect={selectionMode ? toggleSelectForDelete : undefined}
            onEnterSelectionMode={enterSelectionMode}
            onExitSelectionMode={exitSelectionMode}
            onSelectAll={toggleSelectAll}
            onBulkDelete={() => {
              void handleBulkDelete();
            }}
            closingSessions={sessionCloses.closing}
            onCloseSession={sessionCloses.requestClose}
            notices={sessionsDrawerListNotices(listLoadError, bulkDeleteFailures, sessionCloses.failures)}
            projects={projects}
            projectHomes={projectHomes}
            onEnsureProjectHome={(projectId, homeSessionId) => {
              // The pane switches first; the ensure then streams with its progress in the same
              // toast (`#live-truth` 5/5). The selection this causes starts no resume beside it:
              // the ensure was begun here, before the selection landed, and is that selection's
              // one reactivation.
              handleSelectSession(homeSessionId);
              startEnsure(homeSessionId, projectId);
            }}
            onSetUpProjectHome={openProjectHomeSetup}
            onOpenProjectSettings={handleOpenProjectSettings}
            onNewOrchestrator={openNewSessionModal}
            workQueueClient={drawerClients.workQueueClient}
            sessionToken={sessionToken}
            onOpenProjectStack={handleOpenProjectStack}
            onManualRefresh={manualRefresh}
            starts={starts}
            onDismissStart={dismissStart}
            onRemoveStart={removeStart}
            onOpenStart={handleOpenStart}
          />
          <CloseSessionDialog
            request={sessionCloses.dialog}
            onPreview={sessionCloses.previewClose}
            onCancel={sessionCloses.cancelDialog}
            onConfirm={sessionCloses.confirmDialog}
          />
          {!unknownSession && <SessionsDrawerPaneError message={paneError} />}
          {!unknownSession && resumeRetry.error !== null && (
            <ResumeRetryNotice
              error={resumeRetry.error}
              nextAttemptInSeconds={resumeRetry.nextAttemptInSeconds}
              onCancel={resumeRetry.cancel}
            />
          )}
          {!unknownSession && !paneError && (
            <SessionsDrawerResumeNotice message={attachmentControls.resumeNotice} />
          )}
          {!unknownSession && !paneError && (
            <SessionsDrawerStartNotice message={createNotice} />
          )}
          {/* A resume in flight may block on the session's host's passphrase question
              (`#target-key` 3/3): a target session whose key the target's agent lost. The pane is
              the surface the operator is looking at, and the host doing the resuming is the one
              whose prompt feed is read and answered. */}
          {resuming !== null && (
            <StartPassphrasePrompt
              instanceId={resuming.hostInstanceId}
              active
              sessionToken={sessionToken}
            />
          )}
          {/* A bad deep link surfaces "not found" in the detail pane only — the session list
              stays visible so the operator can pick a valid session. */}
          <SessionsDrawerDetailPane
            location={location}
            setup={setup}
            sessionToken={sessionToken}
            sortedSessions={sortedSessions}
            projects={projects}
            selectedInstanceId={selectedInstanceId ?? ""}
            onHandedOff={handleHandedOff}
            onNotice={handleNotice}
            onOpenSession={handleSelectSession}
            onCloseComposer={closeNewSessionModal}
            onMoreOptions={handleNewSessionMoreOptions}
            onStartMainFor={(projectId, host, spec) => startProjectHome(projectId, host, spec)}
            onProjectChanged={() => reloadProjects()}
            onCloseSettings={closeSettings}
            unknownSession={unknownSession}
            onUnknownHome={handleUnknownHome}
            onStartReady={handleStartReady}
            onStartDismissed={handleStartDismissed}
            sessionPane={(
            <SessionMainPane
              selectedSession={liveSelectedSession}
              attachment={attachment}
              attachmentHint={attachmentHint}
              inspectorState={inspectorState}
              onToggleInspector={() =>
                handleInspectorToggle(selectedSession ? defaultInspectorTab(selectedSession) : undefined)
              }
              onInspectorClose={handleInspectorClose}
              onInspectorExpand={handleInspectorExpand}
              onInspectorRestore={handleInspectorRestore}
              onResume={handleResume}
              onResumeSession={resume}
              reactivation={reactivation}
              onRetryReactivation={retryReactivation}
              resumeInFlight={resuming !== null && resuming.sessionId === selectedSession?.sessionId}
              onDelete={handleDelete}
              onTerminate={handleTerminate}
              terminateInFlight={terminatingSessionId !== null && terminatingSessionId === selectedSession?.sessionId}
              isCreating={mode === "creating"}
              {...sessionPaneClients(mode === "creating", drawerClients, owningHost)}
              host={activeHost}
              sessionToken={sessionToken}
              callerLogin={callerLogin}
              createInitialValues={createInitialValues ?? undefined}
              onCancelCreate={handleCancelCreateAndClear}
              onSessionCreated={handleSessionCreated}
              // TODO(pane-handoff): onStartHandedOff — the modal's hand-off handler, for the create
              // pane and the Work queue tab's Start-session dialog (`#start-tab` 8/8).
              room={room}
              mobileShortcuts={mobileShortcuts}
              onSwitchPeer={handleSelectSession}
              traffic={selectedTraffic}
              projects={projects}
              sessionMetadataBySessionId={sessionMetadataBySessionId}
              onChildSessionStarted={(entry) =>
                handleChildSessionStarted({ ...entry, orchestratorSessionId: "" })
              }
              runtimes={runtimes}
              sessions={sortedSessions}
              focusedRuntimeId={runtimeRegistry.focusedSessionId}
              onSessionRegisterInsert={onSessionRegisterInsert}
              onInsertPathIntoTerminal={handleInsertPathIntoTerminal}
              onSessionDisconnect={onSessionDisconnect}
              onSessionBytes={onSessionBytes}
              buildSessionExecToolClient={buildSessionExecToolClient}
              buildSessionActivityClient={buildSessionActivityClient}
            />
            )}
          />
        </div>
        <SessionHostStatsFooter
          attachment={attachment}
          runtimes={runtimes}
          runtimeRegistry={runtimeRegistry}
        />
      </SessionShell>
    </TooltipProvider>
    </UploadProgressProvider>
    </ActiveTabMemoryProvider>
    </HandedOffStartsProvider>
  );
}
