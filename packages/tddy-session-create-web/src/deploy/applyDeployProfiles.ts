/**
 * Make a session's deployment profiles what the operator picked (`#remote-deploy` 4/8), over the
 * serving daemon's `HostService`, each call routed by its `daemon_instance_id`:
 *
 * 1. for each newly picked profile, `GrantDeployProfile` on the **profile's** host (n1), for the
 *    session on its host and in its project;
 * 2. for each profile no longer picked, `RevokeCrossHostGrant` on the profile's host, with the
 *    grant id the assignment recorded;
 * 3. `SetSessionDeployProfiles` on the **session's** host with the resulting list.
 *
 * Resolves with that list. A failed grant or revoke rejects before the list is written, so the
 * recorded assignments never name a grant that was not issued.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md
 */

import type { Client } from "@connectrpc/connect";
import type { HostService, SessionDeployProfile } from "tddy-client-web/gen/host_pb";
import type { DeployProfilePick } from "./DeployProfilePicker";

export interface ApplyDeployProfilesArgs {
  client: Client<typeof HostService>;
  sessionToken: string;
  sessionId: string;
  /** The host the session runs on: where the list is kept, and the grants' requesting daemon. */
  sessionDaemonInstanceId: string;
  projectId: string;
  /** What the session's host holds now (`ListSessionDeployProfiles`); empty for a new session. */
  current: readonly SessionDeployProfile[];
  /** What the operator picked. */
  wanted: readonly DeployProfilePick[];
}

// TODO(session-assignment): implement — grant the new, revoke the dropped, then set the list.
export async function applyDeployProfiles(args: ApplyDeployProfilesArgs): Promise<SessionDeployProfile[]> {
  void args;
  throw new Error("applyDeployProfiles: TODO(session-assignment)");
}
