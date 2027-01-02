/**
 * Create or edit one deployment profile on one host (`#remote-deploy` 3/8): id, name, summary,
 * runner, command (one argv item per line), target directory, environment (values masked), and the
 * input and output JSON Schemas as JSON text, parsed before `PutDeployProfile`. The daemon's
 * refusal is shown next to the field it names.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md
 */

import type { DeployProfile } from "tddy-client-web/gen/host_pb";

export const DEPLOY_PROFILE_EDITOR_TEST_ID = "deploy-profile-editor";

export interface DeployProfileEditorProps {
  /** The host that owns the profile, as `PutDeployProfile` is addressed. */
  daemonInstanceId: string;
  /** The profile being edited; a new profile when absent. */
  profile?: DeployProfile;
  /** Called with the profile once the daemon saved it. */
  onSaved?: (profile: DeployProfile) => void;
  onCancel?: () => void;
}

// TODO(profiles-ui): implement — the fields, the JSON parse, PutDeployProfile, the refusal.
export function DeployProfileEditor(_props: DeployProfileEditorProps) {
  return null;
}
