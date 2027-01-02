/**
 * Pick deployment profiles from every connected host (`#remote-deploy` 4/8): `ListKnownHosts` on
 * the serving daemon, then `ListDeployProfiles` on each online host, grouped by host, one checkbox
 * per valid profile. Shared by the new-session dialog and the session inspector's Deployments tab.
 *
 * Test ids: `deploy-profile-picker` (the list), `deploy-profile-picker-<host>-<profile>` (a
 * profile's checkbox, checked when it is in `value`).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md
 */

export const DEPLOY_PROFILE_PICKER_TEST_ID = "deploy-profile-picker";

/** A profile on a host, as the picker names it. */
export interface DeployProfilePick {
  daemonInstanceId: string;
  profileId: string;
}

export interface DeployProfilePickerProps {
  /** The profiles checked. */
  value: readonly DeployProfilePick[];
  /** Called with the whole new selection on every toggle. */
  onChange: (picks: DeployProfilePick[]) => void;
  /** Disables every checkbox, e.g. while an assignment is being applied. */
  disabled?: boolean;
}

// TODO(session-assignment): implement — list hosts and their profiles, one checkbox per profile.
export function DeployProfilePicker(_props: DeployProfilePickerProps) {
  return null;
}
