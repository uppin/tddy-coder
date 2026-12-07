/**
 * Acceptance: the per-session **Debug tools** switch (`#app-debug` n1).
 *
 * The switch is mounted on its own against an in-memory `AppDebugService`, so each test asserts the
 * typed `SetSessionGrant` request the switch actually sent.
 *
 * PRD: docs/ft/coder/app-debug-tools.md (§ The per-session switch).
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { AppDebugService } from "tddy-client-web/gen/app_debug_pb";
import {
  SESSION_DEBUG_TOOLS_SWITCH_TEST_ID,
  SessionDebugToolsSwitch,
  type SessionDebugToolsSwitchProps,
} from "../../src/SessionDebugToolsSwitch";

const OPERATOR_TOKEN = "operator-token";

/** A daemon that grants or revokes whatever it is asked to. */
function aDaemonHoldingGrants() {
  return anInMemoryRpcBackend().onUnary(AppDebugService.method.setSessionGrant, (request) => ({
    grant: request.enabled
      ? {
          sessionId: request.sessionId,
          projectId: "tddy-coder",
          grantedBy: "operator",
          grantedAtUnixMs: BigInt(Date.now()),
        }
      : undefined,
  }));
}

type Backend = ReturnType<typeof aDaemonHoldingGrants>;

/** An ordinary session of an eligible project, with the tools effectively on and no grant yet. */
function anOrdinarySession(sessionId: string): Omit<SessionDebugToolsSwitchProps, "client" | "sessionToken"> {
  return {
    sessionId,
    orchestrator: false,
    projectEligible: true,
    toolsEffectivelyOn: true,
    granted: false,
  };
}

function mountRows(backend: Backend, rows: Omit<SessionDebugToolsSwitchProps, "client" | "sessionToken">[]) {
  const client = createClient(AppDebugService, backend.transport());
  cy.mount(
    <ul>
      {rows.map((row) => (
        <li key={row.sessionId}>
          <SessionDebugToolsSwitch {...row} client={client} sessionToken={OPERATOR_TOKEN} />
        </li>
      ))}
    </ul>,
  );
}

function theSwitchOf(sessionId: string) {
  return cy.get(`[data-testid="${SESSION_DEBUG_TOOLS_SWITCH_TEST_ID}-${sessionId}"]`);
}

describe("Session debug tools switch", () => {
  it("appears only on ordinary sessions of eligible projects while the tools are on", () => {
    // Given four sessions, only one of which may be switched on
    mountRows(aDaemonHoldingGrants(), [
      anOrdinarySession("ordinary"),
      { ...anOrdinarySession("orchestrator"), orchestrator: true },
      { ...anOrdinarySession("other-project"), projectEligible: false },
      { ...anOrdinarySession("tools-off"), toolsEffectivelyOn: false },
    ]);

    // Then exactly the ordinary session of the eligible project carries an switch that is off
    theSwitchOf("ordinary").should("exist").and("have.attr", "aria-pressed", "false");
    cy.get(`[data-testid^="${SESSION_DEBUG_TOOLS_SWITCH_TEST_ID}-"]`).should("have.length", 1);
  });

  it("flipping it on asks the daemon to grant that session, and off to revoke it", () => {
    // Given an ordinary session of an eligible project
    const backend = aDaemonHoldingGrants();
    mountRows(backend, [anOrdinarySession("session-1")]);

    // When the operator switches it on and off again
    theSwitchOf("session-1").click();
    theSwitchOf("session-1").should("have.attr", "aria-pressed", "true").find("svg").should("have.class", "text-red-500");
    theSwitchOf("session-1").click();

    // Then the daemon was asked to grant, then revoke, exactly that session
    cy.wrap(null).should(() => {
      const calls = backend.callsTo(AppDebugService.method.setSessionGrant);
      expect(calls.map((call) => [call.sessionId, call.enabled, call.sessionToken])).to.deep.equal([
        ["session-1", true, OPERATOR_TOKEN],
        ["session-1", false, OPERATOR_TOKEN],
      ]);
    });
  });
});
