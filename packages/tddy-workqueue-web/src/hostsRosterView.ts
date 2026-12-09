/**
 * The hosts roster as the Work Queue pane shows it (`#host-roster` 10/10): one row per host with its
 * kind, origin, state, scheduled shutdown, the operations it supports, its running start/stop task
 * and its free disk — read from `HostService.WatchHostRoster`'s `RosterHost`s.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import { HostPowerState, RosterHostKindProto, type RosterHost } from "tddy-client-web/gen/host_pb";

export type RosterHostKindView = "daemon" | "ssh" | "coder" | "vm" | "unknown";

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
  /** The daemon behind this host predates the disk probe: it answers, but cannot report disk
   * until it is updated. A compatibility state the row states at the disk's place. */
  diskNeedsNewerDaemon: boolean;
}

/** A host the operator can add: a known daemon host or a derived host not yet on the roster. */
export interface AddableHostView {
  hostId: string;
  label: string;
  kind: RosterHostKindView;
}

/** One hour, the smaller Extend step. */
export const EXTEND_STEP_MS = 60 * 60 * 1000;

const NO_OPERATIONS: RosterOperationsView = {
  start: false,
  stop: false,
  setShutdown: false,
  extendShutdown: false,
  cancelShutdown: false,
};

const POWER_VIEW: Record<HostPowerState, RosterPowerView> = {
  [HostPowerState.HOST_POWER_UNKNOWN]: "unknown",
  [HostPowerState.HOST_POWER_RUNNING]: "running",
  [HostPowerState.HOST_POWER_STOPPED]: "stopped",
  [HostPowerState.HOST_POWER_STARTING]: "starting",
  [HostPowerState.HOST_POWER_STOPPING]: "stopping",
  [HostPowerState.HOST_POWER_FAILED]: "failed",
};

const KIND_VIEW: Record<RosterHostKindProto, RosterHostKindView> = {
  // The proto leaves the kind unspecified only for a roster entry the daemon has not classified
  // yet; the row shows it as unknown rather than naming a kind it does not know.
  [RosterHostKindProto.ROSTER_HOST_KIND_UNSPECIFIED]: "unknown",
  [RosterHostKindProto.ROSTER_HOST_KIND_DAEMON]: "daemon",
  [RosterHostKindProto.ROSTER_HOST_KIND_SSH]: "ssh",
  [RosterHostKindProto.ROSTER_HOST_KIND_CODER]: "coder",
  [RosterHostKindProto.ROSTER_HOST_KIND_VM]: "vm",
};

/** One `RosterHost` as the section shows it. */
export function rosterRowViewOf(host: RosterHost): RosterHostRowView {
  const lifecycle = host.lifecycle;
  return {
    hostId: host.hostId,
    label: host.label,
    kind: KIND_VIEW[host.kind],
    manual: host.manual,
    viaSessionIds: [...host.viaSessionIds],
    reachable: host.reachable,
    unreachableReason: host.unreachableReason,
    power: lifecycle ? POWER_VIEW[lifecycle.power] : "unknown",
    shutdownAtUnixMs:
      lifecycle?.shutdownAtUnixMs === undefined ? null : Number(lifecycle.shutdownAtUnixMs),
    operations: lifecycle?.capabilities
      ? {
          start: lifecycle.capabilities.start,
          stop: lifecycle.capabilities.stop,
          setShutdown: lifecycle.capabilities.setShutdown,
          extendShutdown: lifecycle.capabilities.extendShutdown,
          cancelShutdown: lifecycle.capabilities.cancelShutdown,
        }
      : NO_OPERATIONS,
    runningTask: host.runningTask
      ? {
          taskId: host.runningTask.taskId,
          daemonInstanceId: host.runningTask.daemonInstanceId,
          kind: host.runningTask.kind,
        }
      : null,
    disk: host.disk
      ? {
          freeBytes: Number(host.disk.freeBytes),
          totalBytes: Number(host.disk.totalBytes),
          low: host.disk.low,
          observedUnixMs: Number(host.disk.observedUnixMs),
        }
      : null,
    diskNeedsNewerDaemon: host.diskNeedsNewerDaemon,
  };
}
