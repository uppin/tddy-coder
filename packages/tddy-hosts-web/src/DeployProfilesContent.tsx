/**
 * The Deployment profiles screen's content (`#remote-deploy` 3/8): every known host, and for each
 * online one the deployment profiles it owns (`ListDeployProfiles`, addressed by the host's
 * `daemon_instance_id`). An invalid profile file is shown with its reason. A profile is created or
 * edited in `DeployProfileEditor` and deleted behind a confirmation.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md
 */

export const DEPLOY_PROFILES_TEST_ID = "deploy-profiles";

// TODO(profiles-ui): implement — ListKnownHosts, then ListDeployProfiles per online host; rows,
// invalid reasons, the editor, Delete behind a confirmation.
export function DeployProfilesContent() {
  return null;
}
