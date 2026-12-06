/**
 * A session's hosts roster for the Work Queue pane (`#host-roster` 10/10): `HostService.WatchHostRoster`
 * on the session's daemon (the whole roster each event), the actions (add, remove, start, stop, extend,
 * cancel the shutdown), and the hosts that can be added (`ListKnownHosts` + `ListDerivedHosts`, minus
 * those already on it). Events from a stream it abandoned are ignored (LiveKit streams ignore abort).
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import { useEffect, useMemo, useRef, useState } from "react";
import type { Client } from "@connectrpc/connect";
import {
  DerivedHostKind,
  HostService,
  ProbeOutcome,
} from "tddy-client-web/gen/host_pb";
import { rpcFailureText, useAuth, useHostClient, useSelectedDaemon } from "tddy-client-web";
import {
  rosterRowViewOf,
  type AddableHostView,
  type RosterHostKindView,
  type RosterHostRowView,
} from "tddy-workqueue-web";

export interface HostRoster {
  hosts: RosterHostRowView[];
  candidates: AddableHostView[];
  error: string | null;
  add(hostId: string): Promise<void>;
  remove(hostId: string): Promise<void>;
  start(hostId: string): Promise<void>;
  stop(hostId: string): Promise<void>;
  extend(hostId: string, byMs: number): Promise<void>;
  cancelShutdown(hostId: string): Promise<void>;
}

const DERIVED_KIND_VIEW: Record<DerivedHostKind, RosterHostKindView> = {
  [DerivedHostKind.UNSPECIFIED]: "unknown",
  [DerivedHostKind.SSH]: "ssh",
  [DerivedHostKind.CODER]: "coder",
  [DerivedHostKind.VM]: "vm",
};

/** The daemon hosts the listing knows, as the picker offers them. */
function knownHostCandidates(known: { hosts: ReadonlyArray<{ instanceId: string; label: string }> }): AddableHostView[] {
  return known.hosts.map((host) => ({
    hostId: host.instanceId,
    label: host.label === "" ? host.instanceId : host.label,
    kind: "daemon",
  }));
}

/** The ssh-config and provider hosts the listing derives, as the picker offers them. */
function derivedHostCandidates(derived: { hosts: ReadonlyArray<{ id: string; label: string; kind: DerivedHostKind }> }): AddableHostView[] {
  return derived.hosts.map((host) => ({
    hostId: host.id,
    label: host.label,
    kind: DERIVED_KIND_VIEW[host.kind],
  }));
}

/**
 * The roster of the session `sessionId`, watched on the daemon that holds it — `daemonInstanceId`
 * when the session names one, the selected daemon otherwise — with the five actions and the hosts
 * the picker can add.
 *
 * Every roster event carries the whole roster, and the server pushes one after each action, so the
 * hook holds only what the stream delivered. The watch is abandoned whenever `sessionId`, the token
 * or the client changes; because the LiveKit transport keeps an abandoned stream delivering
 * (docs/dev/todo/2026-09-15-rpcservice-has-no-cancellation-surface.md), each event is dropped unless
 * it comes from the subscription still open.
 */
export function useHostRoster(sessionId: string, daemonInstanceId: string): HostRoster {
  const { selectedInstanceId } = useSelectedDaemon();
  const client = useHostClient(HostService, daemonInstanceId || selectedInstanceId);
  const { sessionToken } = useAuth();
  const token = sessionToken ?? "";

  const [hosts, setHosts] = useState<RosterHostRowView[]>([]);
  const [listedCandidates, setListedCandidates] = useState<AddableHostView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const generationRef = useRef(0);

  useEffect(() => {
    setHosts([]);
    setListedCandidates([]);
    setError(null);
    if (!client) {
      setError("the session's daemon is not reachable");
      return;
    }
    if (!sessionId || !token) return;

    // A subscription drops every event that is not its own: the LiveKit transport keeps an
    // abandoned stream delivering after the effect that opened it is gone.
    const generation = ++generationRef.current;
    let alive = true;
    const stillCurrent = () => alive && generationRef.current === generation;
    const controller = new AbortController();

    // The pickable hosts are re-listed with the roster: a host the daemon just learned about shows
    // up here as soon as the roster event that carries it does.
    const refreshCandidates = async (): Promise<void> => {
      const [known, derived] = await Promise.all([
        client.listKnownHosts({ sessionToken: token }),
        client.listDerivedHosts({ sessionToken: token, daemonInstanceId }),
      ]);
      if (derived.outcome === ProbeOutcome.FAILED) {
        throw new Error(derived.failureReason === "" ? "the derived-host listing failed" : derived.failureReason);
      }
      if (stillCurrent()) {
        setListedCandidates([...knownHostCandidates(known), ...derivedHostCandidates(derived)]);
      }
    };

    void (async () => {
      try {
        for await (const event of client.watchHostRoster(
          { sessionToken: token, sessionId, daemonInstanceId },
          { signal: controller.signal },
        )) {
          if (!stillCurrent()) break;
          setError(null);
          setHosts(event.hosts.map(rosterRowViewOf));
          await refreshCandidates();
        }
      } catch (err) {
        // An abort on unmount/re-subscribe is not a failure; anything else keeps the last roster
        // and is shown.
        if (stillCurrent() && !(err instanceof DOMException && err.name === "AbortError")) {
          setError(rpcFailureText(err));
        }
      }
    })();

    return () => {
      alive = false;
      controller.abort();
    };
  }, [client, token, sessionId, daemonInstanceId]);

  // The subtraction against the current roster, so a host added a moment ago leaves the picker at
  // once, without waiting for a re-listing.
  const rosterHostIds = useMemo(() => new Set(hosts.map((host) => host.hostId)), [hosts]);
  const candidates = useMemo(
    () => listedCandidates.filter((candidate) => !rosterHostIds.has(candidate.hostId)),
    [listedCandidates, rosterHostIds],
  );

  // Each action's answer reaches the hook through the roster event the server pushes after it; a
  // failed action is reported and nothing is held beyond what the stream delivered.
  const action = async (
    call: (client: Client<typeof HostService>) => Promise<unknown>,
  ): Promise<void> => {
    if (!client) {
      setError("the session's daemon is not reachable");
      return;
    }
    try {
      await call(client);
    } catch (err) {
      setError(rpcFailureText(err));
    }
  };

  return useMemo(
    () => ({
      hosts,
      candidates,
      error,
      add: (hostId: string) =>
        action((c) => c.addRosterHost({ sessionToken: token, sessionId, hostId, daemonInstanceId })),
      remove: (hostId: string) =>
        action((c) => c.removeRosterHost({ sessionToken: token, sessionId, hostId, daemonInstanceId })),
      start: (hostId: string) =>
        action((c) => c.startHost({ sessionToken: token, hostId, requestedBySessionId: sessionId })),
      stop: (hostId: string) =>
        action((c) => c.stopHost({ sessionToken: token, hostId, requestedBySessionId: sessionId })),
      extend: (hostId: string, byMs: number) =>
        action((c) => c.extendHostShutdown({ sessionToken: token, hostId, byMs: BigInt(byMs) })),
      cancelShutdown: (hostId: string) =>
        action((c) => c.cancelHostShutdown({ sessionToken: token, hostId })),
    }),
    [hosts, candidates, error, client, token, sessionId, daemonInstanceId],
  );
}
