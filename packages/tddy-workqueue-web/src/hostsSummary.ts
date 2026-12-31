import type { RosterHostRowView } from "./hostsRosterView";

/** The roster in three counts, for the Work Queue bar's one-line Hosts summary. */
export interface HostsSummary {
  /** Answering and not powered down: `running`, or a daemon whose power the roster cannot read. */
  active: number;
  /** Changing state: `starting` or `stopping` — the bar's yellow indicator. */
  transitioning: number;
  /** Not available: `stopped`, `failed`, or not answering whatever its last known state. */
  stopped: number;
}

/**
 * Counts the roster for the summary. A host that does not answer is stopped for the operator's
 * purposes, even when its last known power reads `running`; a reachable host of `unknown` power — a
 * daemon with no lifecycle to report — is active, since it answers.
 */
export function hostsSummary(hosts: ReadonlyArray<RosterHostRowView>): HostsSummary {
  const summary: HostsSummary = { active: 0, transitioning: 0, stopped: 0 };
  for (const host of hosts) {
    if (host.power === "starting" || host.power === "stopping") summary.transitioning += 1;
    else if (!host.reachable || host.power === "stopped" || host.power === "failed") summary.stopped += 1;
    else summary.active += 1;
  }
  return summary;
}
