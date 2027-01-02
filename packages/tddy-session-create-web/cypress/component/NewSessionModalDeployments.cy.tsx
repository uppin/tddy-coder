/**
 * Acceptance: the operator picks deployment profiles in NewSessionModal, and they are assigned to
 * the session once its start has created it (`#remote-deploy` 4/8) — through the hand-off's
 * `onSucceeded`, since the dialog closes as soon as the start has its task.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md
 */

import { create } from "@bufbuild/protobuf";
import {
  CrossHostGrantSchema,
  DeployProfileEntrySchema,
  DeployProfileSchema,
  DeployRunner,
  HostService,
  KnownHostEntrySchema,
} from "tddy-client-web/gen/host_pb";
import {
  aModalWorld,
  MODAL_PROJECT,
  mountTheModal,
  SERVER,
  STARTED_SESSION,
  WORKSTATION,
} from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

/** The modal's world, with the build server owning one deployment profile. */
function aWorldWithProfiles() {
  return aModalWorld().implement(HostService, {
    listKnownHosts: async () => ({
      hosts: [
        create(KnownHostEntrySchema, { instanceId: WORKSTATION, label: "workstation", online: true }),
        create(KnownHostEntrySchema, { instanceId: SERVER, label: "build-server", online: true }),
      ],
    }),
    listDeployProfiles: async (request) => ({
      profiles:
        request.daemonInstanceId === SERVER
          ? [
              create(DeployProfileEntrySchema, {
                id: "server-code",
                profile: create(DeployProfileSchema, {
                  id: "server-code",
                  name: "Server code to /opt/app",
                  runner: DeployRunner.SCRIPT,
                  command: ["true"],
                  targetDir: "/opt/app",
                  inputSchemaJson: '{"type":"object"}',
                }),
              }),
            ]
          : [],
    }),
    grantDeployProfile: async (request) => ({
      grant: create(CrossHostGrantSchema, {
        grantId: "grant-server-code",
        requestingSessionId: request.requestingSessionId,
        requestingDaemonInstanceId: request.requestingDaemonInstanceId,
        projectId: request.projectId,
        profileId: request.profileId,
      }),
    }),
    setSessionDeployProfiles: async () => ({}),
  });
}

describe("NewSessionModal — deployment profiles", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("assigns the picked profiles once the session has started", () => {
    // Given
    const backend = aWorldWithProfiles();
    mountTheModal(backend);
    modal.chooseKind("coding");
    modal.write("Deploy the server code");
    cy.get(`[data-testid="deploy-profile-picker-${SERVER}-server-code"]`).check();

    // When
    modal.start();

    // Then
    cy.get("@onHandedOff").should("have.been.calledOnce");
    cy.wrap(null).should(() => {
      const grants = backend.callsTo(HostService.method.grantDeployProfile);
      expect(grants).to.have.length(1);
      expect(grants[0].daemonInstanceId, "granted on the profile's host").to.equal(SERVER);
      expect(grants[0].profileId).to.equal("server-code");
      expect(grants[0].requestingSessionId).to.equal(STARTED_SESSION);
      expect(grants[0].requestingDaemonInstanceId).to.equal(WORKSTATION);
      expect(grants[0].projectId).to.equal(MODAL_PROJECT);

      const sets = backend.callsTo(HostService.method.setSessionDeployProfiles);
      expect(sets).to.have.length(1);
      expect(sets[0].daemonInstanceId, "recorded on the session's host").to.equal(WORKSTATION);
      expect(sets[0].sessionId).to.equal(STARTED_SESSION);
      expect(sets[0].profiles.map((p) => [p.daemonInstanceId, p.profileId, p.grantId])).to.deep.equal([
        [SERVER, "server-code", "grant-server-code"],
      ]);
    });
  });

  it("starts without assigning anything when no profile is picked", () => {
    // Given
    const backend = aWorldWithProfiles();
    mountTheModal(backend);
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");
    cy.get(`[data-testid="deploy-profile-picker-${SERVER}-server-code"]`).should("not.be.checked");

    // When
    modal.start();

    // Then
    cy.get("@onHandedOff").should("have.been.calledOnce");
    cy.wrap(null).should(() => {
      expect(backend.callsTo(HostService.method.grantDeployProfile)).to.have.length(0);
      expect(backend.callsTo(HostService.method.setSessionDeployProfiles)).to.have.length(0);
    });
  });
});
