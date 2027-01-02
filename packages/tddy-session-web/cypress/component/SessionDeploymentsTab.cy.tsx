/**
 * Acceptance tests: the operator assigns deployment profiles to a session from the inspector's
 * Deployments tab (`#remote-deploy` 4/8).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  CrossHostGrantSchema,
  DeployProfileEntrySchema,
  DeployProfileSchema,
  DeployRunner,
  HostService,
  KnownHostEntrySchema,
  SessionDeployProfileSchema,
  type SessionDeployProfile,
} from "tddy-client-web/gen/host_pb";
import { SESSION_DEPLOYMENTS_TAB_TEST_ID, SessionDeploymentsTab } from "../../src/SessionDeploymentsTab";

const SESSION = "session-a";
const SESSION_HOST = "udoo-instance";
const PROJECT = "p-robot";
const MAC = "mantas-mac";

function anEntry(id: string, name: string) {
  return create(DeployProfileEntrySchema, {
    id,
    profile: create(DeployProfileSchema, {
      id,
      name,
      runner: DeployRunner.SCRIPT,
      command: ["true"],
      targetDir: "/tmp",
      inputSchemaJson: '{"type":"object"}',
    }),
  });
}

const IOS_SIM = create(SessionDeployProfileSchema, {
  daemonInstanceId: MAC,
  profileId: "ios-sim-dev-client",
  grantId: "grant-ios",
});

/** The session's host holds `assigned`; the Mac owns two profiles, the session's host one. */
function aWorld(assigned: SessionDeployProfile[] = []) {
  return anInMemoryRpcBackend().implement(HostService, {
    listKnownHosts: async () => ({
      hosts: [
        create(KnownHostEntrySchema, { instanceId: MAC, label: "mantas-mac", online: true }),
        create(KnownHostEntrySchema, { instanceId: SESSION_HOST, label: "mantas-udoo-ros", online: true }),
      ],
    }),
    listDeployProfiles: async (request) => ({
      profiles:
        request.daemonInstanceId === MAC
          ? [anEntry("ios-sim-dev-client", "iOS simulator — Expo dev client"), anEntry("android-emu", "Android emulator")]
          : [anEntry("server-code", "Server code to /opt/app")],
    }),
    listSessionDeployProfiles: async () => ({ profiles: assigned }),
    grantDeployProfile: async (request) => ({
      grant: create(CrossHostGrantSchema, {
        grantId: `grant-${request.profileId}`,
        requestingSessionId: request.requestingSessionId,
        requestingDaemonInstanceId: request.requestingDaemonInstanceId,
        projectId: request.projectId,
        profileId: request.profileId,
      }),
    }),
    revokeCrossHostGrant: async () => ({ revoked: true }),
    setSessionDeployProfiles: async () => ({}),
  });
}

const tab = () => cy.get(`[data-testid="${SESSION_DEPLOYMENTS_TAB_TEST_ID}"]`);
const checkbox = (host: string, profile: string) =>
  cy.get(`[data-testid="deploy-profile-picker-${host}-${profile}"]`);

function mountTheTab(backend: ReturnType<typeof aWorld>) {
  cy.mountWithClients(
    <SessionDeploymentsTab sessionId={SESSION} sessionDaemonInstanceId={SESSION_HOST} projectId={PROJECT} />,
    backend,
  );
}

describe("SessionDeploymentsTab", () => {
  it("lists profiles of every connected host and the ones assigned", () => {
    mountTheTab(aWorld([IOS_SIM]));

    tab().should("contain.text", "iOS simulator — Expo dev client");
    tab().should("contain.text", "Android emulator");
    tab().should("contain.text", "Server code to /opt/app");
    checkbox(MAC, "ios-sim-dev-client").should("be.checked");
    checkbox(MAC, "android-emu").should("not.be.checked");
    checkbox(SESSION_HOST, "server-code").should("not.be.checked");
  });

  it("assigning grants on the profile's host and records the assignment", () => {
    const backend = aWorld([IOS_SIM]);
    mountTheTab(backend);

    checkbox(SESSION_HOST, "server-code").check();

    cy.wrap(null).should(() => {
      const grants = backend.callsTo(HostService.method.grantDeployProfile);
      expect(grants).to.have.length(1);
      expect(grants[0].daemonInstanceId, "granted on the profile's host").to.equal(SESSION_HOST);
      expect(grants[0].profileId).to.equal("server-code");
      expect(grants[0].requestingSessionId).to.equal(SESSION);
      expect(grants[0].requestingDaemonInstanceId).to.equal(SESSION_HOST);
      expect(grants[0].projectId).to.equal(PROJECT);

      const sets = backend.callsTo(HostService.method.setSessionDeployProfiles);
      expect(sets).to.have.length(1);
      expect(sets[0].daemonInstanceId, "recorded on the session's host").to.equal(SESSION_HOST);
      expect(sets[0].sessionId).to.equal(SESSION);
      expect(
        sets[0].profiles.map((p) => [p.daemonInstanceId, p.profileId, p.grantId]),
      ).to.deep.equal([
        [MAC, "ios-sim-dev-client", "grant-ios"],
        [SESSION_HOST, "server-code", "grant-server-code"],
      ]);
    });
    checkbox(SESSION_HOST, "server-code").should("be.checked");
  });

  it("unassigning revokes the grant and records the removal", () => {
    const backend = aWorld([IOS_SIM]);
    mountTheTab(backend);

    checkbox(MAC, "ios-sim-dev-client").uncheck();

    cy.wrap(null).should(() => {
      const revokes = backend.callsTo(HostService.method.revokeCrossHostGrant);
      expect(revokes).to.have.length(1);
      expect(revokes[0].daemonInstanceId, "revoked on the profile's host").to.equal(MAC);
      expect(revokes[0].grantId).to.equal("grant-ios");
      expect(backend.callsTo(HostService.method.grantDeployProfile)).to.have.length(0);

      const sets = backend.callsTo(HostService.method.setSessionDeployProfiles);
      expect(sets).to.have.length(1);
      expect(sets[0].daemonInstanceId).to.equal(SESSION_HOST);
      expect(sets[0].profiles).to.have.length(0);
    });
    checkbox(MAC, "ios-sim-dev-client").should("not.be.checked");
  });
});
