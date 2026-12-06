/**
 * `SessionManager` — the single place that owns the sessions drawer's list, its refresh, and the
 * change events, so the screen component doesn't scatter that logic across effects.
 *
 * It merges two sources into one sorted, de-duplicated list:
 * - the sessions the **selected host** lists, pulled via an injected `fetcher` (RPC), refreshed on
 *   demand and whenever the window-bound `sessionsRefreshBridge` fires (`requestSessionsRefresh()`
 *   from anywhere). The selected host is asked with `includePeers`, so it answers for every
 *   connected host — each row naming its host in `daemonInstanceId`, inactive sessions included;
 * - the **live cross-host** sessions, observed as LiveKit coder participants in the common room.
 *
 * It is a plain observable store (subscribe/notify, snapshot cached for `useSyncExternalStore`) with
 * no React or RPC dependency of its own — those are fed in — so it is unit-testable in isolation.
 */

import { useCallback, useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import { Code, ConnectError, type Client } from "@connectrpc/connect";
import { SessionService, type SessionEntry, type SessionListEvent } from "tddy-client-web/gen/session_pb";
import type { SessionMetadata } from "./lib/sessionParticipantMetadata";
import { sortSessionsByCreation } from "./utils/sessionSort";
import { mergeActiveAndFetchedSessions, sessionParticipantsFromParticipants, type SessionParticipant } from "./utils/crossHostSessions";
import { subscribeSessionsRefresh } from "./lib/sessionsRefreshBridge";
import { hostNotConnectedText, rpcFailureText } from "tddy-client-web";
import { useHostLabel } from "tddy-client-web";
import {
  DEFAULT_RECONNECT_BACKOFF,
  nextReconnectDelay,
  type ReconnectBackoff,
} from "./reconnectBackoff";

/**
 * Pulls the sessions the selected host lists — its own and, with `includePeers`, every connected
 * host's (typically `client.listSessions(...)`).
 */
export type SessionFetcher = () => Promise<SessionEntry[]>;

/**
 * How often the manager re-pulls the selected host's sessions so externally-observed liveness
 * changes (a session's PID dying, or a session ended from another client) surface without a reload.
 * Short enough to feel real-time for a status indicator, cheap enough for a background poll.
 */
export const REFRESH_INTERVAL_MS = 2000;

/**
 * Follows the selected host's session list (typically `client.watchSessions(...)`): yields the
 * stream's events until `signal` aborts. While a watcher is set and its stream is open, the manager
 * does not pull `ListSessions` at all — the stream is the list.
 */
export type SessionWatcher = (signal: AbortSignal) => AsyncIterable<SessionListEvent>;

/**
 * How a failed `WatchSessions` stream is retried: the delay doubles from `firstMs` to `maxMs`.
 * The shape and the doubling live in `reconnectBackoff.ts`, shared with the attach retry.
 */
export type WatchReconnect = ReconnectBackoff;

export const DEFAULT_WATCH_RECONNECT: WatchReconnect = DEFAULT_RECONNECT_BACKOFF;

export interface SessionManagerOptions {
  watchReconnect?: WatchReconnect;
}

export class SessionManager {
  private readonly watchReconnect: WatchReconnect;

  constructor(options: SessionManagerOptions = {}) {
    this.watchReconnect = options.watchReconnect ?? DEFAULT_WATCH_RECONNECT;
    this.reconnectDelayMs = this.watchReconnect.firstMs;
  }

  /**
   * Follow the selected host's list through `watcher` instead of polling it: a `snapshot` replaces
   * the list, `upsert` and `removed` patch it, `unreachable` names the silent peers. A stream that
   * fails shows why in {@link loadError}, is opened again after the {@link WatchReconnect} delay, and
   * the error clears on its next event. `null` stops watching and goes back to the fetcher.
   */
  setWatcher(watcher: SessionWatcher | null): void {
    this.closeWatch();
    this.watcher = watcher;
    this.watchBlocked = false;
    this.reconnectDelayMs = this.watchReconnect.firstMs;
    if (watcher) {
      this.stopPolling();
      if (this.visible) this.openWatch();
    } else {
      this.resumePolling();
    }
  }

  /**
   * Whether the drawer's tab is visible. A hidden tab closes its stream (nobody is looking); a tab
   * shown again opens a new one and starts from its fresh snapshot.
   */
  setVisible(visible: boolean): void {
    if (visible === this.visible) return;
    this.visible = visible;
    if (!visible) {
      this.closeWatch();
    } else if (this.watcher && !this.watchBlocked) {
      this.reconnectDelayMs = this.watchReconnect.firstMs;
      this.openWatch();
    }
  }

  private watcher: SessionWatcher | null = null;
  private visible = true;
  private watchController: AbortController | null = null;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private reconnectDelayMs = DEFAULT_WATCH_RECONNECT.firstMs;
  private watchBlocked = false;
  private started = false;

  private closeWatch(): void {
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    const controller = this.watchController;
    this.watchController = null;
    controller?.abort();
    this.settleRepair();
  }

  /** The watch a pending repair is settled by, and what settles it. */
  private repairWatch: AbortController | null = null;
  private repairSettle: (() => void) | null = null;

  /** A repair settles the moment its watch is closed again, no matter why. */
  private settleRepair(): void {
    this.repairWatch = null;
    const settle = this.repairSettle;
    this.repairSettle = null;
    settle?.();
  }

  /**
   * Open a watch, returning its controller — or `null` when nothing was opened (no watcher, a
   * hidden tab, a blocked host, or a watch already open).
   */
  private openWatch(): AbortController | null {
    if (!this.watcher || !this.visible || this.watchBlocked) return null;
    if (this.watchController) return null;
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    const controller = new AbortController();
    this.watchController = controller;
    void this.runWatch(controller);
    return controller;
  }

  private async runWatch(controller: AbortController): Promise<void> {
    const watcher = this.watcher;
    if (!watcher) return;
    try {
      for await (const event of watcher(controller.signal)) {
        if (controller.signal.aborted || this.watchController !== controller) return;
        this.reconnectDelayMs = this.watchReconnect.firstMs;
        this.applyWatchEvent(event);
        // The repair's first applied event is its snapshot: the repair has settled into the store.
        if (this.repairWatch === controller) this.settleRepair();
      }
      // A stream that ends on its own is reopened after the reconnect delay.
      if (controller.signal.aborted || this.watchController !== controller) return;
      if (this.repairWatch === controller) this.settleRepair();
      this.watchController = null;
      this.scheduleReconnect();
    } catch (err) {
      if (controller.signal.aborted || this.watchController !== controller) return;
      this.watchController = null;
      if (ConnectError.from(err).code === Code.Unimplemented) {
        this.watchBlocked = true;
        this.selectedHostSessions = [];
        const host = this.selectedInstanceId || "the selected host";
        this.cachedLoadError = `${host} needs an upgrade to list sessions — this host does not serve WatchSessions.`;
        this.recompute();
        if (this.repairWatch === controller) this.settleRepair();
        return;
      }
      this.setLoadError(rpcFailureText(err));
      if (this.repairWatch === controller) this.settleRepair();
      this.scheduleReconnect();
    }
  }

  private scheduleReconnect(): void {
    if (!this.watcher || !this.visible || this.watchBlocked) return;
    if (this.reconnectTimer !== null) return;
    const delay = this.reconnectDelayMs;
    this.reconnectDelayMs = nextReconnectDelay(this.reconnectDelayMs, this.watchReconnect);
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      this.openWatch();
    }, delay);
  }

  private applyWatchEvent(event: SessionListEvent): void {
    switch (event.event.case) {
      case "snapshot":
        this.selectedHostSessions = [...event.event.value.sessions];
        break;
      case "upsert": {
        const entry = event.event.value;
        const index = this.selectedHostSessions.findIndex(
          (s) => s.sessionId === entry.sessionId && s.daemonInstanceId === entry.daemonInstanceId,
        );
        if (index >= 0) {
          const next = [...this.selectedHostSessions];
          next[index] = entry;
          this.selectedHostSessions = next;
        } else {
          this.selectedHostSessions = [...this.selectedHostSessions, entry];
        }
        break;
      }
      case "removed": {
        const { sessionId, daemonInstanceId } = event.event.value;
        this.selectedHostSessions = this.selectedHostSessions.filter(
          (s) => !(s.sessionId === sessionId && s.daemonInstanceId === daemonInstanceId),
        );
        break;
      }
      case "unreachable":
      case undefined:
        break;
    }
    this.cachedLoadError = null;
    this.recompute();
  }

  private stopPolling(): void {
    if (this.refreshIntervalId !== null) {
      window.clearInterval(this.refreshIntervalId);
      this.refreshIntervalId = null;
    }
  }

  private resumePolling(): void {
    if (!this.started || this.refreshIntervalId !== null) return;
    this.refreshIntervalId = window.setInterval(() => this.refresh(), REFRESH_INTERVAL_MS);
  }

  private selectedHostSessions: SessionEntry[] = [];
  private optimistic: SessionEntry[] = [];
  private activeParticipants: SessionParticipant[] = [];
  private selectedInstanceId = "";
  private fetcher: SessionFetcher | null = null;
  private cached: SessionEntry[] = [];
  private cachedSessionMetadata: ReadonlyMap<string, SessionMetadata> = new Map();
  private cachedLoadError: string | null = null;
  private readonly listeners = new Set<() => void>();
  private unsubscribeBridge: (() => void) | null = null;
  private refreshIntervalId: number | null = null;

  /** Start listening for window-bound refresh requests and periodic polling. Returns a disposer. */
  start(): () => void {
    this.started = true;
    this.unsubscribeBridge ??= subscribeSessionsRefresh(() => this.refresh());
    if (!this.watcher) {
      this.refreshIntervalId ??= window.setInterval(() => this.refresh(), REFRESH_INTERVAL_MS);
    } else if (this.visible && !this.watchBlocked) {
      // A watcher held across a stop (React keeps the hook's ref across a StrictMode remount)
      // opens its stream here: `stop` below closed it, and the fresh open's first snapshot is the
      // reconciliation.
      this.openWatch();
    }
    return () => this.stop();
  }

  stop(): void {
    this.started = false;
    this.unsubscribeBridge?.();
    this.unsubscribeBridge = null;
    if (this.refreshIntervalId !== null) {
      window.clearInterval(this.refreshIntervalId);
      this.refreshIntervalId = null;
    }
    // A stopped manager has no subscribers: its screen is gone. Its stream would keep receiving
    // events into state nobody reads — one more open watch per remount against the daemon's
    // one-feed-per-user registry — so it is closed here, and `start` opens a fresh one.
    this.closeWatch();
  }

  /**
   * Set the selected host's session source; triggers an immediate refresh.
   *
   * `null` means no wire reaches the host, and `unavailableReason` says so: it becomes the
   * {@link loadError} instead of leaving the list looking like a host with no sessions.
   */
  setFetcher(fetcher: SessionFetcher | null, unavailableReason: string | null = null): void {
    this.fetcher = fetcher;
    if (!fetcher) this.setLoadError(unavailableReason);
    // A watch open is the list — nothing to pull behind it, and no reason to churn it. The fetcher
    // primes the list only when there is no watch to reconcile through.
    if (!this.watcher) void this.refresh();
  }

  setActiveParticipants(participants: SessionParticipant[]): void {
    this.activeParticipants = participants;
    this.recompute();
  }

  /** How many pulls {@link refresh} has started, and the newest whose answer is applied. */
  private pullsStarted = 0;
  private newestPullApplied = 0;

  setSelectedInstanceId(instanceId: string): void {
    if (instanceId === this.selectedInstanceId) return;
    this.selectedInstanceId = instanceId;
    this.recompute();
  }

  /** Optimistically add a session (e.g. a background pr-stack start) until the next refresh. */
  addOptimisticSession(entry: SessionEntry): void {
    if (this.optimistic.some((s) => s.sessionId === entry.sessionId)) return;
    this.optimistic = [...this.optimistic, entry];
    this.recompute();
  }

  /**
   * Re-pull the selected host's sessions. No-op until a fetcher is set.
   *
   * While a watch is open the stream is the list — a pull behind its back would race it — so a
   * repair is instead the stream's own reconciliation: the watch is closed and opened fresh, and
   * its first snapshot is the host's current answer. That is what a tab shown again gets, and what
   * a stream that has gone quiet — frames that stopped arriving, an event lost in transit — would
   * otherwise never see again: with the watcher set, polling is stopped, and a stream that neither
   * ends nor errors never reconnects, so the drawer's list would stand still until a reload.
   * A hidden tab asks no repair (its show reopens); a host that answered `Unimplemented` keeps its
   * upgrade notice rather than re-erroring against it.
   *
   * A failed pull keeps the last good list and records why in {@link loadError}; the next pull that
   * succeeds clears it. Resolves once this pull has settled into the store; never rejects.
   */
  refresh(): Promise<void> {
    if (this.watcher) {
      if (this.visible && !this.watchBlocked) {
        this.closeWatch();
        const controller = this.openWatch();
        if (controller) {
          // The repair settles when the reopened watch applies its first event, fails, ends, or
          // is closed again — never on a quiet reopened stream.
          this.repairWatch = controller;
          return new Promise<void>((resolve) => {
            this.repairSettle = resolve;
          });
        }
      }
      return Promise.resolve();
    }
    const fetcher = this.fetcher;
    if (!fetcher) return Promise.resolve();
    // A pull can outlast the poll interval (the selected host waits on its peers), so pulls
    // overlap; an answer older than one already applied is dropped rather than reverting the list.
    const pull = ++this.pullsStarted;
    return fetcher()
      .then((sessions) => {
        if (this.fetcher !== fetcher || pull < this.newestPullApplied) return;
        this.newestPullApplied = pull;
        this.selectedHostSessions = sessions;
        this.cachedLoadError = null;
        this.recompute();
      })
      .catch((err: unknown) => {
        if (this.fetcher !== fetcher || pull < this.newestPullApplied) return;
        this.setLoadError(rpcFailureText(err));
      });
  }

  /** Why the selected host's sessions could not be pulled; `null` while the last pull succeeded. */
  get loadError(): string | null {
    return this.cachedLoadError;
  }

  private setLoadError(error: string | null): void {
    if (error === this.cachedLoadError) return;
    this.cachedLoadError = error;
    for (const listener of this.listeners) listener();
  }

  /** The current merged, sorted list. Stable reference until the next change (safe for snapshots). */
  get sessions(): SessionEntry[] {
    return this.cached;
  }

  /**
   * Per-session `session` metadata parsed from live participants, keyed by `sessionId`. Updated on
   * every recompute. The screen overlays these onto drawer rows + the inspector for active
   * sessions whose metadata is richer than the daemon's `ListSessions` enrichment.
   */
  get sessionMetadataBySessionId(): ReadonlyMap<string, SessionMetadata> {
    return this.cachedSessionMetadata;
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private recompute(): void {
    const byId = new Map<string, SessionEntry>();
    for (const s of this.selectedHostSessions) byId.set(s.sessionId, s);
    for (const s of this.optimistic) if (!byId.has(s.sessionId)) byId.set(s.sessionId, s);
    this.cached = sortSessionsByCreation(
      mergeActiveAndFetchedSessions(
        Array.from(byId.values()),
        this.activeParticipants,
        this.selectedInstanceId,
      ),
    );
    const meta = new Map<string, SessionMetadata>();
    for (const p of this.activeParticipants) {
      if (p.sessionMetadata) meta.set(p.sessionId, p.sessionMetadata);
    }
    this.cachedSessionMetadata = meta;
    for (const listener of this.listeners) listener();
  }
}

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

  return { sessions, addOptimisticSession, sessionMetadataBySessionId, loadError, refresh };
}
