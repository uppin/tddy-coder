/**
 * Acceptance tests: adding a key to the serving daemon's own agent answers its passphrase prompt
 * through the daemon's prompt store (`#vault-prompt` 2/5).
 *
 * The store takes the passphrase in plaintext over the local link, so the page encrypts nothing —
 * and it takes it only from this machine, so a page opened over the LAN is told where to type it.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostService, HostSshAgentSchema, ProbeOutcome, type HostSshAgent } from "tddy-client-web/gen/host_pb";
import { OperatorPromptResolution } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostAddKeyAction } from "../../src/HostAddKeyAction";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { byTestId } from "../support/testIds";
import { hostAddKeyPage as addKey, hostPassphraseDialogPage } from "../support/pages/hostsScreenPage";

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

/** The daemon serving the page, whose own agent the key is added to. */
const HOST = "workstation-1";
const PASSPHRASE = "correct horse battery staple";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";

const dialog = {
  root: () => hostPassphraseDialogPage.root(HOST),
  input: hostPassphraseDialogPage.input,
  submit: hostPassphraseDialogPage.submit,
  thisMachineOnly: () => byTestId("operator-prompt-this-machine-only"),
};

function anEmptyAgent(): HostSshAgent {
  return create(HostSshAgentSchema, { outcome: ProbeOutcome.OK, reachable: true, keys: [] });
}

/** The serving daemon: its prompt store, and an add that waits until the prompt is answered. */
function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      ...aHostPromptFeed().handlers,
      addHostKey: () => new Promise(() => undefined),
    })
    .implement(store.service, store.handlers);
}

function mountAddKey(store: OperatorPromptStoreDouble, origin: string) {
  cy.mountWithClients(
    <HostAddKeyAction instanceId={HOST} sshAgent={anEmptyAgent()} origin={origin} />,
    theServingDaemon(store),
    { daemons: [{ instanceId: HOST, label: HOST }], servingInstanceId: HOST },
  );
}

/** Spies on the browser's Web Crypto, which the store path must never touch. */
function watchWebCrypto() {
  cy.window().then((win) => {
    cy.spy(win.crypto.subtle, "encrypt").as("encrypt");
    cy.spy(win.crypto.subtle, "importKey").as("importKey");
  });
}

/** The add the operator started asks for the key's passphrase, once the store's feed is open. */
function theAddAsksForThePassphrase(store: OperatorPromptStoreDouble) {
  // Short and named: until the surface subscribes, every later step would time out on a symptom.
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() => store.raise({ promptId: "prompt-1", daemonInstanceId: HOST, subject: KEY_PATH }));
}

describe("Adding a key to the serving daemon through its prompt store", () => {
  it("add_key_answers_this_daemons_prompt_through_the_store", () => {
    // Given the dashboard opened at localhost on the daemon's host
    const store = anOperatorPromptStore();
    watchWebCrypto();
    mountAddKey(store, "http://localhost:8899");

    // When the operator adds a key, and the daemon asks for its passphrase
    addKey.addKey(HOST, KEY_PATH);
    theAddAsksForThePassphrase(store);
    dialog.root().should("contain.text", KEY_PATH);
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store received the passphrase as typed, for that prompt, and nothing was encrypted
    cy.wrap(null).should(() =>
      expect(store.answers().map(({ daemonInstanceId, promptId, answer }) => ({ daemonInstanceId, promptId, answer })))
        .to.deep.equal([{ daemonInstanceId: HOST, promptId: "prompt-1", answer: PASSPHRASE }]),
    );
    cy.get("@encrypt").should("not.have.been.called");
    cy.get("@importKey").should("not.have.been.called");
    // ...and the dialog closed once the store reported the prompt answered
    dialog.root().should("not.exist");
  });

  it("closes the dialog when the store reports the prompt withdrawn", () => {
    // Given the dialog open for the add's prompt
    const store = anOperatorPromptStore();
    mountAddKey(store, "http://localhost:8899");
    addKey.addKey(HOST, KEY_PATH);
    theAddAsksForThePassphrase(store);
    dialog.root().should("exist");

    // When the daemon withdraws it (the add gave up)
    cy.then(() => store.resolve("prompt-1", OperatorPromptResolution.CANCELLED));

    // Then the dialog closes, with nothing sent
    dialog.root().should("not.exist");
    cy.then(() => expect(store.answers()).to.have.length(0));
  });

  it("a_lan_origin_sees_the_prompt_and_is_told_to_answer_from_this_machine", () => {
    // Given the dashboard opened over the LAN
    const store = anOperatorPromptStore();
    mountAddKey(store, "http://192.168.1.20:8899");

    // When the add asks for the passphrase
    addKey.addKey(HOST, KEY_PATH);
    theAddAsksForThePassphrase(store);

    // Then the operator sees the question and where to answer it, with no field to type into
    dialog.root().should("contain.text", KEY_PATH);
    dialog.thisMachineOnly().should("contain.text", "Tddy Desktop").and("contain.text", "localhost");
    dialog.input().should("not.exist");
  });
});
