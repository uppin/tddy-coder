/**
 * A session's hosts roster for the Work Queue pane (`#host-roster` 10/10): `HostService.WatchHostRoster`
 * on the session's daemon (the whole roster each event), the actions (add, remove, start, stop, extend,
 * cancel the shutdown), and the hosts that can be added (`ListKnownHosts` + `ListDerivedHosts`, minus
 * those already on it). Events from a stream it abandoned are ignored (LiveKit streams ignore abort).
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import type { AddableHostView, RosterHostRowView } from "tddy-workqueue-web";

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

export function useHostRoster(sessionId: string, daemonInstanceId: string): HostRoster {
  void sessionId;
  void daemonInstanceId;
  // TODO(roster-web): implement
  return {
    hosts: [],
    candidates: [],
    error: null,
    add: async () => {},
    remove: async () => {},
    start: async () => {},
    stop: async () => {},
    extend: async () => {},
    cancelShutdown: async () => {},
  };
}
