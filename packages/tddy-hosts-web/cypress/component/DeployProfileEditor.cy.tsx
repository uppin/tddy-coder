/**
 * Acceptance tests: the operator creates and edits a deployment profile on a host
 * (`#remote-deploy` 3/8).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { DeployProfileSchema, DeployRunner, HostService } from "tddy-client-web/gen/host_pb";
import {
  DEPLOY_PROFILE_EDITOR_TEST_ID,
  DeployProfileEditor,
} from "../../src/DeployProfileEditor";

const HOST = "mantas-mac";
const AS_TYPED = { parseSpecialCharSequences: false, delay: 0 };

const field = (name: string) => cy.get(`[data-testid="${DEPLOY_PROFILE_EDITOR_TEST_ID}-${name}"]`);

function aSavingBackend() {
  return anInMemoryRpcBackend().implement(HostService, {
    putDeployProfile: async () => ({ saved: true, invalidField: "", invalidReason: "" }),
  });
}

describe("DeployProfileEditor", () => {
  it("creates a profile on the chosen host", () => {
    const backend = aSavingBackend();
    cy.mountWithClients(
      <DeployProfileEditor daemonInstanceId={HOST} onSaved={cy.stub().as("onSaved")} />,
      backend,
    );

    field("id").type("ios-sim-dev-client");
    field("name").type("iOS simulator — Expo dev client");
    field("runner").select("service");
    field("command").type("xcrun\nsimctl\ninstall\nbooted\n{{input.app}}", AS_TYPED);
    field("target-dir").type("~/tddy-deploy/ios-sim");
    field("input-schema").type(
      '{"type":"object","properties":{"app":{"type":"string","x-tddy-transfer":"directory"}}}',
      AS_TYPED,
    );
    field("save").click();

    cy.wrap(null).should(() => {
      const calls = backend.callsTo(HostService.method.putDeployProfile);
      expect(calls).to.have.length(1);
      expect(calls[0].daemonInstanceId).to.equal(HOST);
      const profile = calls[0].profile!;
      expect(profile.id).to.equal("ios-sim-dev-client");
      expect(profile.name).to.equal("iOS simulator — Expo dev client");
      expect(profile.runner).to.equal(DeployRunner.SERVICE);
      expect(profile.command).to.deep.equal(["xcrun", "simctl", "install", "booted", "{{input.app}}"]);
      expect(profile.targetDir).to.equal("~/tddy-deploy/ios-sim");
      expect(JSON.parse(profile.inputSchemaJson)).to.deep.equal({
        type: "object",
        properties: { app: { type: "string", "x-tddy-transfer": "directory" } },
      });
      expect(profile.outputSchemaJson, "no output schema").to.equal("");
    });
    cy.get("@onSaved").should("have.been.calledOnce");
  });

  it("shows the daemon's validation error next to the input schema", () => {
    const backend = anInMemoryRpcBackend().implement(HostService, {
      putDeployProfile: async () => ({
        saved: false,
        invalidField: "input_schema",
        invalidReason: "`no-such-type` is not a valid type",
      }),
    });
    cy.mountWithClients(
      <DeployProfileEditor daemonInstanceId={HOST} onSaved={cy.stub().as("onSaved")} />,
      backend,
    );

    field("id").type("broken");
    field("name").type("Broken");
    field("command").type("true");
    field("target-dir").type("/tmp");
    field("input-schema").type('{"type":"no-such-type"}', AS_TYPED);
    field("save").click();

    field("input-schema-error").should("contain.text", "`no-such-type` is not a valid type");
    cy.get("@onSaved").should("not.have.been.called");
  });

  it("masks environment values", () => {
    const profile = create(DeployProfileSchema, {
      id: "ios-sim-dev-client",
      name: "iOS simulator — Expo dev client",
      runner: DeployRunner.SCRIPT,
      command: ["true"],
      targetDir: "/tmp",
      environment: { EXPO_TOKEN: "a-secret-token" },
      inputSchemaJson: '{"type":"object"}',
    });

    cy.mountWithClients(
      <DeployProfileEditor daemonInstanceId={HOST} profile={profile} />,
      aSavingBackend(),
    );

    field("env-value-EXPO_TOKEN").should("have.attr", "type", "password");
    cy.get(`[data-testid="${DEPLOY_PROFILE_EDITOR_TEST_ID}"]`).should(
      "not.contain.text",
      "a-secret-token",
    );
  });

  it("refuses a schema that is not JSON before saving", () => {
    const backend = aSavingBackend();
    cy.mountWithClients(<DeployProfileEditor daemonInstanceId={HOST} />, backend);

    field("id").type("not-json");
    field("name").type("Not JSON");
    field("command").type("true");
    field("target-dir").type("/tmp");
    field("input-schema").type("{not json", AS_TYPED);
    field("save").click();

    field("input-schema-error").should("be.visible");
    cy.wrap(null).should(() => {
      expect(backend.callsTo(HostService.method.putDeployProfile)).to.have.length(0);
    });
  });
});
