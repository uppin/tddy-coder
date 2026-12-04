/**
 * The hosts roster as the Work Queue pane shows it (`#host-roster` 10/10): one row per host with its
 * kind, origin, state, scheduled shutdown, the operations it supports, its running start/stop task
 * and its free disk — read from `HostService.WatchHostRoster`'s `RosterHost`s.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import type { RosterHost } from "tddy-client-web/gen/host_pb";

export type RosterHostKindView = "daemon" | "ssh" | "coder" | "vm";

export type RosterPowerView = "running" | "stopped" | "starting" | "stopping" | "failed" | "unknown";

/** What a host supports, as its lifecycle advertises it. */
export interface RosterOperationsView {
  start: boolean;
  stop: boolean;
  setShutdown: boolean;
  extendShutdown: boolean;
  cancelShutdown: boolean;
}

export interface RosterHostRowView {
  hostId: string;
  label: string;
  kind: RosterHostKindView;
  /** Added by hand; otherwise automatic, from `viaSessionIds`. */
  manual: boolean;
  viaSessionIds: string[];
  reachable: boolean;
  unreachableReason: string;
  power: RosterPowerView;
  /** `null` when no shutdown is scheduled. */
  shutdownAtUnixMs: number | null;
  operations: RosterOperationsView;
  runningTask: { taskId: string; daemonInstanceId: string; kind: string } | null;
  disk: { freeBytes: number; totalBytes: number; low: boolean; observedUnixMs: number } | null;
}

/** A host the operator can add: a known daemon host or a derived host not yet on the roster. */
export interface AddableHostView {
  hostId: string;
  label: string;
  kind: RosterHostKindView;
}

/** One `RosterHost` as the section shows it. */
export function rosterRowViewOf(host: RosterHost): RosterHostRowView {
  void host;
  // TODO(roster-web): implement
  throw new Error("rosterRowViewOf is not implemented");
}
