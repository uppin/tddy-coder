/**
 * The cross-host grants a host holds, on its Hosts row (`#remote-deploy` 1/9): each approved
 * action with its requesting session, project, target and scope, and a Revoke that makes the next
 * such action ask the operator again.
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
