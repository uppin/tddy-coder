/**
 * Acceptance tests: a host's deploy-profile grants, listed and revoked (`#remote-deploy` 1/8).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CrossHostGrantSchema, HostService } from "tddy-client-web/gen/host_pb";
import {
  HOST_CROSS_HOST_GRANTS_TEST_ID,
  HostCrossHostGrants,
} from "../../src/HostCrossHostGrants";

const HOST = "mantas-mac";

const GRANTED_BY_THE_OPERATOR = create(CrossHostGrantSchema, {
  grantId: "grant-1",
  requestingSessionId: "session-1",
  requestingDaemonInstanceId: "udoo-instance",
  projectId: "expo-app",
  profileId: "ios-sim-dev-client",
  grantedBySessionId: "",
  grantedAtUnixMs: BigInt(1_798_900_000_000),
});

const GRANTED_BY_AN_ORCHESTRATOR = create(CrossHostGrantSchema, {
  grantId: "grant-2",
  requestingSessionId: "session-2",
  requestingDaemonInstanceId: "udoo-instance",
  projectId: "expo-app",
  profileId: "android-emu-dev-client",
  grantedBySessionId: "orchestrator-1",
  grantedAtUnixMs: BigInt(1_798_900_100_000),
});

const grants = () => cy.get(`[data-testid="${HOST_CROSS_HOST_GRANTS_TEST_ID}"]`);

describe("HostCrossHostGrants", () => {
  it("lists a host's grants with who granted each and revokes one", () => {
    let held = [GRANTED_BY_THE_OPERATOR, GRANTED_BY_AN_ORCHESTRATOR];
    const backend = anInMemoryRpcBackend().implement(HostService, {
      listCrossHostGrants: async () => ({ grants: held }),
      revokeCrossHostGrant: async (request) => {
        const revoked = held.some((grant) => grant.grantId === request.grantId);
        held = held.filter((grant) => grant.grantId !== request.grantId);
        return { revoked };
      },
    });

    cy.mountWithClients(<HostCrossHostGrants daemonInstanceId={HOST} />, backend);

    grants().should("contain.text", "ios-sim-dev-client");
    grants().should("contain.text", "session-1");
    grants().should("contain.text", "operator");
    grants().should("contain.text", "orchestrator-1");
    grants().find(`[data-testid="${HOST_CROSS_HOST_GRANTS_TEST_ID}-revoke-grant-1"]`).click();
    cy.wrap(null).should(() => {
      expect(
        backend
          .callsTo(HostService.method.revokeCrossHostGrant)
          .map((call) => [call.daemonInstanceId, call.grantId]),
      ).to.deep.equal([[HOST, "grant-1"]]);
    });
    grants().should("not.contain.text", "ios-sim-dev-client");
    grants().should("contain.text", "android-emu-dev-client");
  });
});
