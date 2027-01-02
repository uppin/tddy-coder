/**
 * The session inspector's **Deployments** tab (`#remote-deploy` 4/8): the deployment profiles this
 * session may use, picked from every connected host (`DeployProfilePicker`). It reads the
 * session's list with `ListSessionDeployProfiles` on the session's host, and applies a change with
 * `applyDeployProfiles`: grant or revoke on the profile's host, then `SetSessionDeployProfiles`.
 *
 * Test ids: `session-deployments-tab`, `session-deployments-tab-error`, and the picker's own.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md
 */

export const SESSION_DEPLOYMENTS_TAB_TEST_ID = "session-deployments-tab";

export interface SessionDeploymentsTabProps {
  sessionId: string;
  /** The host the session runs on. */
  sessionDaemonInstanceId: string;
  projectId: string;
}

// TODO(session-assignment): implement — list the session's profiles, the picker, apply on toggle.
export function SessionDeploymentsTab(_props: SessionDeploymentsTabProps) {
  return null;
}
