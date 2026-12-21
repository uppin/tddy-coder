/**
 * Acceptance test (`#vault-prompt` 3/5): a start on a daemon whose credential vault is locked asks,
 * over the create-session form, to unlock the vault on that daemon — and the answer goes to the
 * serving daemon's prompt store in plaintext, never encrypted in the browser.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md
 */

import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostPromptKind, HostPromptOperation, HostService } from "tddy-client-web/gen/host_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostStartPassphrasePrompt } from "../../src/app/HostStartPassphrasePrompt";
import { mountWithRpc } from "../support/rpc/inMemory";
import { withSelectedDaemonServedBy } from "../support/rpc/withSelectedDaemon";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { hostPassphraseDialogPage as dialog } from "../support/pages/hostsScreenPage";

/** How long the surface has to open the store's feed after mount. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

/** The daemon serving the page, which is the one starting the session. */
const SERVING_HOST = { instanceId: "local", label: "workstation" };
const OWNER = "ada";
const PASSPHRASE = "correct horse battery staple";
const SESSION_TOKEN = "session-token-of-the-operator";

function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, { ...aHostPromptFeed().handlers })
    .implement(store.service, store.handlers);
}

function mountStart(store: OperatorPromptStoreDouble) {
  mountWithRpc(
    withSelectedDaemonServedBy(
      <HostStartPassphrasePrompt instanceId={SERVING_HOST.instanceId} active={true} sessionToken={SESSION_TOKEN} />,
      [SERVING_HOST],
      SERVING_HOST.instanceId,
    ),
    theServingDaemon(store),
  );
}

describe("A start on a daemon whose credential vault is locked", () => {
  it("the_start_form_asks_to_unlock_the_vault_on_the_named_daemon", () => {
    // Given a start in flight on the serving daemon, whose vault is locked
    const store = anOperatorPromptStore();
    cy.window().then((win) => cy.spy(win.crypto.subtle, "encrypt").as("encrypt"));
    mountStart(store);
    cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
      expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
    );

    // When the start asks for the vault's passphrase
    cy.then(() =>
      store.raise({
        promptId: "prompt-vault-1",
        daemonInstanceId: SERVING_HOST.instanceId,
        kind: HostPromptKind.VAULT_PASSPHRASE,
        subject: `the credential vault of ${OWNER} on ${SERVING_HOST.label}`,
        operation: HostPromptOperation.VAULT_SESSION_START,
      }),
    );

    // Then the form asks to unlock the credential vault on that daemon — not an SSH key
    dialog
      .root(SERVING_HOST.instanceId)
      .should("contain.text", `Unlock the credential vault on ${SERVING_HOST.label}`)
      .and("not.contain.text", "SSH key");

    // And when the operator types it, the store gets it as typed and nothing was encrypted
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();
    cy.wrap(null).should(() =>
      expect(store.answers()).to.deep.equal([
        {
          sessionToken: SESSION_TOKEN,
          daemonInstanceId: SERVING_HOST.instanceId,
          promptId: "prompt-vault-1",
          answer: PASSPHRASE,
          answerBytes: new TextEncoder().encode(PASSPHRASE),
        },
      ]),
    );
    cy.get("@encrypt").should("not.have.been.called");
    dialog.root(SERVING_HOST.instanceId).should("not.exist");
  });
});
