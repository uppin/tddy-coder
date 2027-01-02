/**
 * Acceptance tests: the operator sees and deletes each host's deployment profiles
 * (`#remote-deploy` 3/8).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  DeployProfileEntrySchema,
  DeployProfileSchema,
  DeployRunner,
  HostService,
  KnownHostEntrySchema,
  type DeployProfileEntry,
} from "tddy-client-web/gen/host_pb";
import { DEPLOY_PROFILES_TEST_ID, DeployProfilesContent } from "../../src/DeployProfilesContent";

const MAC = create(KnownHostEntrySchema, {
  instanceId: "mantas-mac",
  label: "mantas-mac",
  online: true,
  isLocal: true,
});
const UDOO = create(KnownHostEntrySchema, {
  instanceId: "udoo-instance",
  label: "mantas-udoo-ros",
  online: true,
});
const OFFLINE = create(KnownHostEntrySchema, {
  instanceId: "old-box",
  label: "old-box",
  online: false,
});

function aProfile(id: string, name: string): DeployProfileEntry {
  return create(DeployProfileEntrySchema, {
    id,
    profile: create(DeployProfileSchema, {
      id,
      name,
      runner: DeployRunner.SCRIPT,
      command: ["true"],
      targetDir: "~/tddy-deploy",
      inputSchemaJson: '{"type":"object"}',
    }),
  });
}

const screen = () => cy.get(`[data-testid="${DEPLOY_PROFILES_TEST_ID}"]`);

/** A serving daemon that knows `hosts`, and the profiles each host owns. */
function aBackend(profilesOf: Record<string, DeployProfileEntry[]>) {
  return anInMemoryRpcBackend().implement(HostService, {
    listKnownHosts: async () => ({ hosts: [MAC, UDOO, OFFLINE] }),
    listDeployProfiles: async (request) => ({
      profiles: profilesOf[request.daemonInstanceId] ?? [],
    }),
    deleteDeployProfile: async (request) => {
      const before = profilesOf[request.daemonInstanceId] ?? [];
      profilesOf[request.daemonInstanceId] = before.filter((e) => e.id !== request.profileId);
      return { deleted: before.length !== profilesOf[request.daemonInstanceId].length };
    },
  });
}

describe("DeployProfilesContent", () => {
  it("lists each connected host's profiles", () => {
    const backend = aBackend({
      "mantas-mac": [aProfile("ios-sim-dev-client", "iOS simulator — Expo dev client")],
      "udoo-instance": [aProfile("server-code", "Server code to /opt/app")],
    });

    cy.mountWithClients(<DeployProfilesContent />, backend);

    screen().should("contain.text", "iOS simulator — Expo dev client");
    screen().should("contain.text", "Server code to /opt/app");
    screen().should("contain.text", "mantas-udoo-ros");
    cy.wrap(null).should(() => {
      const asked = backend
        .callsTo(HostService.method.listDeployProfiles)
        .map((call) => call.daemonInstanceId)
        .sort();
      expect(asked, "only online hosts are asked").to.deep.equal(["mantas-mac", "udoo-instance"]);
    });
  });

  it("shows an invalid profile with its reason", () => {
    const backend = aBackend({
      "mantas-mac": [
        create(DeployProfileEntrySchema, {
          id: "broken",
          invalidReason: "name: invalid type: sequence, expected a string",
        }),
      ],
    });

    cy.mountWithClients(<DeployProfilesContent />, backend);

    screen().should("contain.text", "broken");
    screen().should("contain.text", "name: invalid type: sequence, expected a string");
  });

  it("deletes a profile after confirmation", () => {
    const backend = aBackend({
      "mantas-mac": [aProfile("ios-sim-dev-client", "iOS simulator — Expo dev client")],
    });
    cy.mountWithClients(<DeployProfilesContent />, backend);

    cy.get(`[data-testid="${DEPLOY_PROFILES_TEST_ID}-delete-mantas-mac-ios-sim-dev-client"]`).click();
    cy.wrap(null).should(() => {
      expect(
        backend.callsTo(HostService.method.deleteDeployProfile),
        "nothing is deleted before the confirmation",
      ).to.have.length(0);
    });
    cy.get(`[data-testid="${DEPLOY_PROFILES_TEST_ID}-delete-confirm"]`).click();

    cy.wrap(null).should(() => {
      expect(
        backend
          .callsTo(HostService.method.deleteDeployProfile)
          .map((call) => [call.daemonInstanceId, call.profileId]),
      ).to.deep.equal([["mantas-mac", "ios-sim-dev-client"]]);
    });
    screen().should("not.contain.text", "iOS simulator — Expo dev client");
  });
});
