/**
 * The deploy-profile grants a host holds, on its Hosts row (`#remote-deploy` 1/8): which session
 * (on which host, in which project) may run which of this host's deployment profiles, who granted
 * it — the operator or an orchestrator session — and a Revoke after which that session can no
 * longer run the profile.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md
 */

export const HOST_CROSS_HOST_GRANTS_TEST_ID = "host-cross-host-grants";

export interface HostCrossHostGrantsProps {
  /** The host holding the grants, as `ListCrossHostGrants` is addressed. */
  daemonInstanceId: string;
}

// TODO(cross-host-approval): implement — ListCrossHostGrants on mount, one row per grant, Revoke.
export function HostCrossHostGrants(_props: HostCrossHostGrantsProps) {
  return null;
}
