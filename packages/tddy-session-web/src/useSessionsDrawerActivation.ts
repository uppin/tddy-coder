import { useEffect } from "react";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import type { HostConnection } from "tddy-client-web/connections/types";
import { hostNotConnected } from "tddy-client-web";
import type { UseAppLocationResult } from "tddy-client-web";
import { owningHostForSession } from "./utils/crossHostSessions";
import { attachActionForSnapshot } from "./attachClaim";
import { nextInspectorState } from "./inspectorState";
import type { InspectorDrawerState } from "./SessionInspectorDrawer";
import type { SessionRuntimeRegistry } from "./sessionRuntimeRegistry";
import type { UseSessionAttachmentResult } from "./useSessionAttachment";
import type { SessionsDrawerAttachClaims } from "./useSessionsDrawerAttachClaims";
import type { useSessionsDrawerInspector } from "./useSessionsDrawerInspector";
import { defaultInspectorTab } from "./defaultInspectorTab";
import { PARAM_CODE, PARAM_FULL, PARAM_INSPECTOR, type AppLocation } from "tddy-client-web";

export interface UseSessionsDrawerActivationArgs {
  claims: SessionsDrawerAttachClaims;
  location: AppLocation;
  setParams: UseAppLocationResult["setParams"];
  selectedSessionId: string | null;
  inspectorTabParam: string;
  inspectorState: InspectorDrawerState;
  applyInspectorState: ReturnType<typeof useSessionsDrawerInspector>["applyInspectorState"];
  sortedSessions: SessionEntry[];
  selectedSession: SessionEntry | null;
  listGeneration: number;
  runtimeRegistry: SessionRuntimeRegistry;
  attachment: UseSessionAttachmentResult["state"];
  connectSession: UseSessionAttachmentResult["connectSession"];
  restoreAttachment: UseSessionAttachmentResult["restore"];
  resetAttachment: UseSessionAttachmentResult["reset"];
  connectHost: (hostId: string | null) => HostConnection | null;
  selectedInstanceId: string | null;
  sessionToken: string;
  /** A daemon instance id's display label — names the host an attach could not reach. */
  hostLabelForInstance: (instanceId: string) => string;
  /**
   * An attach owed to the selected session could not even be attempted: no wire reaches its owning
   * host. Reported rather than skipped, which used to leave a live session on a blank pane.
   */
  reportAttachFailure: (error: unknown) => void;
}

/**
 * The URL-named session ↔ attachment sync: activate the selected session once the list has loaded,
 * track its liveness across polls, and open the inspector on an attach error. The three effects run
 * in this order, as they always have.
 */
export function useSessionsDrawerActivation({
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
}: UseSessionsDrawerActivationArgs): void {
  const {
    attachClaimRef,
    settleAttach,
    cancelAttachRetry,
    attachRetryGeneration,
    attachRetry,
    activatedSessionIdRef,
    firstActivationPendingRef,
    awaitingCreatedSessionIdRef,
    setUnknownSession,
  } = claims;

  /**
   * Activate whichever session the URL names, once the list has loaded: set the inspector's default
   * state and attach the session. One effect serves every way the selection can change — a drawer
   * click, a deep link on load, Back/Forward, a pasted link — because they all just change the URL.
   *
   * Attaching here rather than in the click handler is what makes Back re-attach: `handleSelect`
   * only navigates.
   */
  useEffect(() => {
    if (!selectedSessionId) {
      activatedSessionIdRef.current = null;
      cancelAttachRetry();
      setUnknownSession(false);
      // `inspector` / `full` / `code` describe a session's panes; with no session selected they
      // describe nothing. Drop them so "back to sessions" cannot leave a URL claiming an open
      // inspector over an empty pane. `replace` — this is cleanup, not a destination.
      if (location.params[PARAM_INSPECTOR] || location.params[PARAM_FULL] || location.params[PARAM_CODE]) {
        setParams(
          { [PARAM_INSPECTOR]: null, [PARAM_FULL]: null, [PARAM_CODE]: null },
          { replace: true },
        );
      }
      return;
    }
    // A retry owed to a session the operator has moved away from is stopped, not fired.
    const pendingRetry = attachRetry.pendingSessionId;
    if (pendingRetry !== null && pendingRetry !== selectedSessionId) {
      cancelAttachRetry(pendingRetry);
    }
    if (activatedSessionIdRef.current === selectedSessionId) return;
    if (sortedSessions.length === 0) return; // list not loaded yet — retry on the next change
    const session = sortedSessions.find((s) => s.sessionId === selectedSessionId);
    if (!session && awaitingCreatedSessionIdRef.current === selectedSessionId) return; // just created — retry on the next change
    awaitingCreatedSessionIdRef.current = null;
    activatedSessionIdRef.current = selectedSessionId;
    const honourUrlInspector = firstActivationPendingRef.current && inspectorTabParam !== "";
    firstActivationPendingRef.current = false;

    if (!session) {
      // The URL names an id that is not in the loaded list — surface a not-found state.
      setUnknownSession(true);
      return;
    }
    setUnknownSession(false);

    // A deep link that asked for a tab keeps it; otherwise the inspector takes its default state,
    // which is closed whatever the session's liveness: an active session shows its terminal, an
    // inactive one shows its recorded activities, and neither has the drawer opened for it.
    if (!honourUrlInspector) {
      const selected = nextInspectorState({ open: false, expanded: false }, { type: "select" });
      applyInspectorState(selected.open ? "open" : "closed", { replace: true });
    }

    // Fast path — the session's runtime is already mounted in the registry (it was attached
    // earlier and stays alive across focus switches). Restore the attachment from the registry's
    // stored connection params so the screen re-evaluates state for the newly selected session
    // WITHOUT an RPC round-trip: no re-connect, no fresh ClaimTerminalControl, no token race, and
    // the existing terminal stream keeps flowing. The registry effect below re-focuses it.
    // The claim is taken inside each branch rather than for any registry hit: a registry entry that
    // is no longer connected restores nothing, so claiming on it would block the resume this dormant
    // session is about to be given.
    const existing = runtimeRegistry.get(selectedSessionId);
    if (existing?.connection) {
      attachClaimRef.current = { sessionId: selectedSessionId, listGeneration };
      restoreAttachment({
        state: { status: "connected", connection: existing.connection },
        hint: existing.hint ?? null,
      });
      return;
    }

    // Slow path — not yet attached. Reset so the attachment effect re-evaluates state for the new
    // selection, then connect to this session's owning daemon. `activeClient` is derived from
    // `selectedSession`, which this render may not have caught up to, so build the client for this
    // session's owner directly rather than reading `activeClient` here.
    resetAttachment();
    // An attach is owed for a live session only; a dormant one has no process to attach to and shows
    // its recorded activities instead. Recording which id this effect took the attach for is what
    // keeps the liveness effect below from issuing a second `ConnectSession` for the same session.
    attachClaimRef.current = session.isActive
      ? { sessionId: selectedSessionId, listGeneration }
      : null;
    if (session.isActive) {
      const owner = owningHostForSession(session, selectedInstanceId ?? "");
      const owningHost = connectHost(owner);
      if (owningHost) {
        // `connectSession` never rejects: a failed attach is its `error` state, settled here.
        void connectSession(selectedSessionId, sessionToken, owningHost).then((attached) =>
          settleAttach(selectedSessionId, attached),
        );
      } else {
        // Nothing was attached, so nothing is claimed: the liveness effect below attaches once a
        // wire to the owner registers (`connectHost` changes identity then).
        attachClaimRef.current = null;
        reportAttachFailure(hostNotConnected(hostLabelForInstance(owner)));
      }
    }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedSessionId, sortedSessions]);

  /**
   * Track the selected session's liveness across polls: attach it when it comes alive, and release
   * the attach claim when it dies.
   *
   * A session can come alive under the operator — resumed from the pane's top bar, or resumed
   * elsewhere and observed on the next list poll — and the activation effect above only runs once per
   * *selection*, so without this the pane would keep showing recorded activities until the session
   * was re-selected. Attaching here is what lets the base view return to the terminal on its own, as
   * `docs/ft/web/inactive-session-activities.md` § Resume states.
   *
   * Releasing on death matters just as much: the same session can be resumed again without the
   * selection ever changing, and that resume owes a fresh `ConnectSession`. Holding the claim past
   * the death would silently swallow every resume after the first.
   *
   * Which of the three the snapshot owes is `attachActionForSnapshot`'s to decide — including why a
   * dormant reading on the claim's own snapshot is not yet evidence of death.
   */
  useEffect(() => {
    if (!selectedSession) return;
    // A session that has ended owes no retry: the bounded backoff stops with its liveness.
    if (!selectedSession.isActive) cancelAttachRetry(selectedSession.sessionId);
    const action = attachActionForSnapshot({
      session: selectedSession,
      claim: attachClaimRef.current,
      listGeneration,
    });
    switch (action) {
      case "hold":
        return;
      case "release":
        cancelAttachRetry(selectedSession.sessionId);
        attachClaimRef.current = null;
        return;
      case "attach":
        break;
    }
    // A retry that comes due while the tab is hidden does not fire: showing the tab again
    // opens a fresh watch whose snapshot re-runs this effect.
    if (typeof document !== "undefined" && document.visibilityState === "hidden") {
      cancelAttachRetry(selectedSession.sessionId);
      return;
    }
    const owner = owningHostForSession(selectedSession, selectedInstanceId ?? "");
    const owningHost = connectHost(owner);
    if (!owningHost) {
      // Unclaimed, as above — the next `connectHost` that reaches the owner re-runs this effect.
      reportAttachFailure(hostNotConnected(hostLabelForInstance(owner)));
      return;
    }
    attachClaimRef.current = { sessionId: selectedSession.sessionId, listGeneration };
    const attachedId = selectedSession.sessionId;
    void connectSession(attachedId, sessionToken, owningHost).then((attached) =>
      settleAttach(attachedId, attached),
    );
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedSession, selectedInstanceId, connectHost, listGeneration, attachRetryGeneration]);

  // React to attachment status changes: an attach **error** opens the inspector so the operator sees
  // the problem — that is a failure to surface, not a liveness state. Every other status leaves the
  // drawer alone. A session that simply has nothing to attach to ("idle" for an inactive session) no
  // longer opens it: that session's pane shows its recorded activities instead.
  useEffect(() => {
    if (!selectedSessionId) return;
    if (attachment.status === "error" && inspectorState !== "expanded") {
      applyInspectorState("open", {
        replace: true,
        defaultTab: selectedSession ? defaultInspectorTab(selectedSession) : undefined,
      });
    }
  // These transitions are driven by the attachment, not by the URL: re-running them whenever
  // `inspectorState`/`applyInspectorState` change would fight the operator's own toggles.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attachment.status, selectedSessionId]);
}
