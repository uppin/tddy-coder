import { describe, expect, it } from "bun:test";
import type { RosterHostRowView, RosterPowerView } from "./hostsRosterView";
import { hostsSummary } from "./hostsSummary";

function host(hostId: string, power: RosterPowerView, reachable = true): RosterHostRowView {
  return {
    hostId,
    label: hostId,
    kind: "daemon",
    manual: true,
    viaSessionIds: [],
    reachable,
    unreachableReason: reachable ? "" : "did not answer",
    power,
    shutdownAtUnixMs: null,
    operations: { start: false, stop: false, setShutdown: false, extendShutdown: false, cancelShutdown: false },
    runningTask: null,
    disk: null,
    diskNeedsNewerDaemon: false,
  };
}

describe("hostsSummary", () => {
  it("counts an empty roster as nothing at all", () => {
    expect(hostsSummary([])).toEqual({ active: 0, transitioning: 0, stopped: 0 });
  });

  it("counts running hosts and answering daemons of unknown power as active", () => {
    expect(hostsSummary([host("a", "running"), host("b", "unknown")])).toEqual({
      active: 2,
      transitioning: 0,
      stopped: 0,
    });
  });

  it("counts starting and stopping hosts as transitioning", () => {
    expect(hostsSummary([host("a", "starting"), host("b", "stopping")])).toEqual({
      active: 0,
      transitioning: 2,
      stopped: 0,
    });
  });

  it("counts stopped, failed and unreachable hosts as stopped", () => {
    expect(
      hostsSummary([host("a", "stopped"), host("b", "failed"), host("c", "running", false), host("d", "unknown", false)]),
    ).toEqual({ active: 0, transitioning: 0, stopped: 4 });
  });
});
