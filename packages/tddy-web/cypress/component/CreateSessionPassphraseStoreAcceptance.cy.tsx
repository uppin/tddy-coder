/**
 * Acceptance test: a start cloning on the serving daemon asks for the key's passphrase through the
 * daemon's prompt store (`#vault-prompt` 2/5) — plaintext over the local link, no Web Crypto, and
 * the dialog closes when the store resolves the prompt.
 *
 * A start on another daemon keeps the per-host path (`CreateSessionClonePassphraseAcceptance`)
 * until `#vault-prompt` 4/5.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md
 */

import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostService, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { OperatorPromptResolution } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostStartPassphrasePrompt } from "../../src/app/HostStartPassphrasePrompt";
import { mountWithRpc } from "../support/rpc/inMemory";
import { withSelectedDaemonServedBy } from "../support/rpc/withSelectedDaemon";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { hostPassphraseDialogPage as dialog } from "../support/pages/hostsScreenPage";

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

/** The daemon serving the page, which is also the one cloning. */
const SERVING_HOST = "local";
const PASSPHRASE = "correct horse battery staple";
const KEY_ON_THE_HOST = "/home/mantas/.ssh/id_rsa";
const SESSION_TOKEN = "session-token-of-the-operator";

function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, { ...aHostPromptFeed().handlers })
    .implement(store.service, store.handlers);
}

function mountStart(store: OperatorPromptStoreDouble) {
  mountWithRpc(
    withSelectedDaemonServedBy(
      <HostStartPassphrasePrompt instanceId={SERVING_HOST} active={true} sessionToken={SESSION_TOKEN} />,
      [{ instanceId: SERVING_HOST, label: "local (this daemon)" }],
      SERVING_HOST,
    ),
    theServingDaemon(store),
  );
}

function theCloneAsksForAPassphrase(store: OperatorPromptStoreDouble) {
  // Short and named: until the surface subscribes, every later step would time out on a symptom.
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() =>
    store.raise({
      promptId: "prompt-1",
      daemonInstanceId: SERVING_HOST,
      subject: KEY_ON_THE_HOST,
      operation: HostPromptOperation.CLONE,
    }),
  );
}

describe("A start on the serving daemon asks through its prompt store", () => {
  it("the_start_forms_dialog_answers_through_the_store_without_web_crypto", () => {
    // Given a start in flight on the daemon serving the page (opened at localhost in this test run)
    const store = anOperatorPromptStore();
    cy.window().then((win) => {
      cy.spy(win.crypto.subtle, "encrypt").as("encrypt");
      cy.spy(win.crypto.subtle, "importKey").as("importKey");
    });
    mountStart(store);

    // When its clone asks for the key's passphrase, and the operator types it
    theCloneAsksForAPassphrase(store);
    dialog.root(SERVING_HOST).should("contain.text", KEY_ON_THE_HOST);
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store received the passphrase as typed, as the operator who started, and the browser
    // encrypted nothing
    cy.wrap(null).should(() =>
      expect(store.answers()).to.deep.equal([
        { sessionToken: SESSION_TOKEN, daemonInstanceId: SERVING_HOST, promptId: "prompt-1", answer: PASSPHRASE, answerBytes: new TextEncoder().encode(PASSPHRASE) },
      ]),
    );
    cy.get("@encrypt").should("not.have.been.called");
    cy.get("@importKey").should("not.have.been.called");
    dialog.root(SERVING_HOST).should("not.exist");
  });

  it("cancelling declines the prompt, so the start stops waiting at once", () => {
    // Given the dialog open for the clone's prompt
    const store = anOperatorPromptStore();
    mountStart(store);
    theCloneAsksForAPassphrase(store);
    dialog.root(SERVING_HOST).should("exist");

    // When the operator cancels
    dialog.cancel().click();

    // Then the prompt is declined — not left to expire — and nothing was answered
    cy.wrap(null).should(() => expect(store.declines()).to.deep.equal(["prompt-1"]));
    cy.then(() => expect(store.answers()).to.have.length(0));
    dialog.root(SERVING_HOST).should("not.exist");
  });

  it("closes the dialog when the store reports the prompt withdrawn", () => {
    const store = anOperatorPromptStore();
    mountStart(store);
    theCloneAsksForAPassphrase(store);
    dialog.root(SERVING_HOST).should("exist");

    cy.then(() => store.resolve("prompt-1", OperatorPromptResolution.CANCELLED));

    dialog.root(SERVING_HOST).should("not.exist");
  });
});
