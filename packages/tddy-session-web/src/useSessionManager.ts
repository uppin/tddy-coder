/**
 * The React binding for the sessions drawer's {@link SessionManager}: wires the RPC client, the
 * common-room participants, and the selected host into a per-screen manager, and returns its
 * reactive merged list plus the ways a screen acts on it.
 *
 * The store itself lives in `./sessionManager` — a plain observable class with no React or RPC
 * dependency of its own, so it stays unit-testable in isolation; this module is the hook that
 * feeds it.
 */

import { useCallback, useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import type { Client } from "@connectrpc/connect";
import { SessionService, type SessionEntry } from "tddy-client-web/gen/session_pb";
import type { SessionMetadata } from "./lib/sessionParticipantMetadata";
import { sessionParticipantsFromParticipants } from "./utils/crossHostSessions";
import { hostNotConnectedText, useHostLabel } from "tddy-client-web";
import { SessionManager } from "./sessionManager";
import type { SessionStart } from "./sessionStarts";

/**
 * React binding for a per-screen {@link SessionManager}: wires the RPC client, common-room
 * participants, and selected host into the manager, and returns its reactive merged list plus a way
 * to add optimistic entries.
 */
export function useSessionManager(
  client: Client<typeof SessionService> | null,
  sessionToken: string,
  participants: ReadonlyArray<{ identity: string; metadata?: string }>,
  selectedInstanceId: string,
): {
  sessions: SessionEntry[];
  addOptimisticSession: (entry: SessionEntry) => void;
  sessionMetadataBySessionId: ReadonlyMap<string, SessionMetadata>;
  /** Why the selected host's list could not be loaded; the last good list stays in `sessions`. */
  loadError: string | null;
  /** Ask for the manager's repair (a pull, or a watch re-open). Resolves once it has settled. */
  refresh: () => Promise<void>;
  /** The starts listed beside the sessions (`#start-tab` 4/8). */
  starts: SessionStart[];
  /** Show a start the moment it is asked for, until the feed lists it. */
  addOptimisticStart: (start: SessionStart) => void;
  /** Drop a dismissed start. */
  removeStart: (daemonInstanceId: string, taskId: string) => void;
} {
  const managerRef = useRef<SessionManager | null>(null);
  managerRef.current ??= new SessionManager();
  const manager = managerRef.current;

  useEffect(() => manager.start(), [manager]);

  useEffect(() => {
    const applyVisibility = () => manager.setVisible(document.visibilityState !== "hidden");
    applyVisibility();
    document.addEventListener("visibilitychange", applyVisibility);
    return () => document.removeEventListener("visibilitychange", applyVisibility);
  }, [manager]);

  useEffect(() => {
    // TODO(start-rows): ask with `includeStarts: true`, so the feed carries the host's starts.
    manager.setWatcher(
      client
        ? (signal) => client.watchSessions({ sessionToken, includePeers: true }, { signal })
        : null,
    );
  }, [manager, client, sessionToken]);

  // No client is no wire to the selected host — said as such, naming it, rather than an empty list.
  const hostLabel = useHostLabel();
  const unavailableReason = hostNotConnectedText(hostLabel(selectedInstanceId));
  useEffect(() => {
    manager.setFetcher(
      client
        ? () =>
            // The selected host fans out to the hosts it is connected to, so an inactive session on
            // another host is listed too; the browser itself asks only the selected host.
            client
              .listSessions({ sessionToken, includePeers: true })
              .then((resp) => resp.sessions as SessionEntry[])
        : null,
      unavailableReason,
    );
  }, [manager, client, sessionToken, unavailableReason]);

  const activeParticipants = useMemo(
    () => sessionParticipantsFromParticipants(participants),
    [participants],
  );
  useEffect(() => {
    manager.setActiveParticipants(activeParticipants);
  }, [manager, activeParticipants]);

  useEffect(() => {
    manager.setSelectedInstanceId(selectedInstanceId);
  }, [manager, selectedInstanceId]);

  const sessions = useSyncExternalStore(
    (listener) => manager.subscribe(listener),
    () => manager.sessions,
    () => manager.sessions,
  );

  const sessionMetadataBySessionId = useSyncExternalStore(
    (listener) => manager.subscribe(listener),
    () => manager.sessionMetadataBySessionId,
    () => manager.sessionMetadataBySessionId,
  );

  const loadError = useSyncExternalStore(
    (listener) => manager.subscribe(listener),
    () => manager.loadError,
    () => manager.loadError,
  );

  const addOptimisticSession = useCallback(
    (entry: SessionEntry) => manager.addOptimisticSession(entry),
    [manager],
  );

  const refresh = useCallback(() => manager.refresh(), [manager]);

  const starts = useSyncExternalStore(
    (listener) => manager.subscribe(listener),
    () => manager.starts,
    () => manager.starts,
  );

  const addOptimisticStart = useCallback(
    (start: SessionStart) => manager.addOptimisticStart(start),
    [manager],
  );

  const removeStart = useCallback(
    (daemonInstanceId: string, taskId: string) => manager.removeStart(daemonInstanceId, taskId),
    [manager],
  );

  return {
    sessions,
    addOptimisticSession,
    sessionMetadataBySessionId,
    loadError,
    refresh,
    starts,
    addOptimisticStart,
    removeStart,
  };
}
