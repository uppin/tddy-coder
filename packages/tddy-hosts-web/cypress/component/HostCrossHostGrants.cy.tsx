/**
 * Acceptance tests: a host's cross-host grants, listed and revoked (`#remote-deploy` 1/9).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  CrossHostGrantSchema,
  CrossHostGrantScope,
  HostService,
} from "tddy-client-web/gen/host_pb";
import {
  HOST_CROSS_HOST_GRANTS_TEST_ID,
  HostCrossHostGrants,
} from "../../src/HostCrossHostGrants";

const HOST = "mantas-mac";

const A_GRANT = create(CrossHostGrantSchema, {
  grantId: "grant-1",
  grantKey: "profile-1",
  requestingSessionId: "session-1",
  requestingDaemonInstanceId: "udoo-instance",
  projectId: "expo-app",
  action: "deploy the Android build",
  target: "emulator-5554 (Pixel 8)",
  scope: CrossHostGrantScope.UNTIL_REVOKED,
  grantedAtUnixMs: BigInt(1_798_900_000_000),
});

const grants = () => cy.get(`[data-testid="${HOST_CROSS_HOST_GRANTS_TEST_ID}"]`);

describe("HostCrossHostGrants", () => {
  it("lists a host's grants and revokes one", () => {
    let held = [A_GRANT];
    const backend = anInMemoryRpcBackend().implement(HostService, {
      listCrossHostGrants: async () => ({ grants: held }),
      revokeCrossHostGrant: async (request) => {
        const revoked = held.some((grant) => grant.grantId === request.grantId);
        held = held.filter((grant) => grant.grantId !== request.grantId);
        return { revoked };
      },
    });

    cy.mountWithClients(<HostCrossHostGrants daemonInstanceId={HOST} />, backend);

    grants().should("contain.text", "expo-app");
    grants().should("contain.text", "emulator-5554 (Pixel 8)");
    grants().find(`[data-testid="${HOST_CROSS_HOST_GRANTS_TEST_ID}-revoke-grant-1"]`).click();
    cy.wrap(null).should(() => {
      expect(
        backend
          .callsTo(HostService.method.revokeCrossHostGrant)
          .map((call) => [call.daemonInstanceId, call.grantId]),
      ).to.deep.equal([[HOST, "grant-1"]]);
    });
    grants().should("not.contain.text", "emulator-5554 (Pixel 8)");
  });
});
