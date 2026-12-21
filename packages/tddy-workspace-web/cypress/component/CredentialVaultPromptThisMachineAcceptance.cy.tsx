/**
 * Acceptance test: the credential vault prompt asks for the passphrase only on the daemon's machine
 * (`#vault-prompt` 1/5).
 *
 * The daemon refuses a passphrase from a caller elsewhere. A dashboard opened at a LAN address
 * would send it across the network in plain http, so the prompt there says where to type it — Tddy
 * Desktop, or the dashboard at localhost on the daemon's host — and offers no field.
 */

import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { VaultState } from "tddy-client-web/gen/auth_pb";
import { anAuthDouble } from "tddy-client-web/testkit";
import { CredentialVaultPrompt } from "../../src/signin/CredentialVaultPrompt";
import { credentialVaultPromptPage } from "../support/pages/credentialVaultPromptPage";

describe("The credential vault prompt on and off the daemon's machine", () => {
  it("a LAN origin shows where to type the passphrase instead of the field", () => {
    // Given a signed-in operator whose vault is locked, on a dashboard opened over the LAN
    const auth = anAuthDouble({ vaultState: VaultState.LOCKED });
    cy.mountWithClients(<CredentialVaultPrompt origin="http://192.168.1.20:8899" />, anInMemoryRpcBackend(), {
      auth,
    });

    // Then the prompt says where the passphrase is accepted, and asks for nothing
    credentialVaultPromptPage
      .thisMachineOnly()
      .should("be.visible")
      .and("contain.text", "Tddy Desktop")
      .and("contain.text", "localhost");
    credentialVaultPromptPage.passphrase().should("not.exist");
    credentialVaultPromptPage.submit().should("not.exist");
  });

  it("a loopback origin shows the passphrase field", () => {
    // Given the same operator on a dashboard opened at localhost on the daemon's host
    const auth = anAuthDouble({ vaultState: VaultState.LOCKED });
    cy.mountWithClients(<CredentialVaultPrompt origin="http://localhost:8899" />, anInMemoryRpcBackend(), { auth });

    // Then the passphrase is asked for as before
    credentialVaultPromptPage.passphrase().should("be.visible");
    credentialVaultPromptPage.thisMachineOnly().should("not.exist");
  });
});
