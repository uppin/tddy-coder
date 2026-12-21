/**
 * Acceptance tests: the passphrase prompt a host raises while a session start is cloning its
 * codebase, shown over the create-session form instead of on the Hosts screen.
 *
 * The prompt and its answer travel through the serving daemon's prompt store (`#vault-prompt`
 * 4/5): the store takes the answer as typed, in plaintext over the local link. What is pinned here
 * is that the *start* surfaces it: only while a start is in flight, for the host that is cloning,
 * with the same guarantees.
 *
 * Feature: docs/ft/daemon/clone-ssh-passphrase.md
 */

import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostStartPassphrasePrompt as StartPassphrasePrompt } from "../../src/app/HostStartPassphrasePrompt";
import { mountWithRpc } from "../support/rpc/inMemory";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { hostPassphraseDialogPage as dialog } from "../support/pages/hostsScreenPage";
import { byTestId } from "../support/testIds";

const CLONING_HOST = "udoo";
const PASSPHRASE = "correct horse battery staple";
const KEY_ON_THE_HOST = "/home/mantas/.ssh/id_rsa";
const THE_NEW_KEY = "SHA256:3q2+7wAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/** The serving daemon, whose store the pane answers through. */
function aCloningHost(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend().implement(store.service, store.handlers);
}

const SESSION_TOKEN = "session-token-of-the-operator";

function mountStart(backend: InMemoryRpcBackend, props: { active: boolean }) {
  mountWithRpc(
    withSelectedDaemon(
      <StartPassphrasePrompt
        instanceId={CLONING_HOST}
        active={props.active}
        sessionToken={SESSION_TOKEN}
      />,
      [{ instanceId: CLONING_HOST, label: CLONING_HOST }],
    ),
    backend,
  );
}

/** Retries until the pane has subscribed to the serving daemon's prompt store. */
function waitForTheStreamToOpen(store: OperatorPromptStoreDouble) {
  cy.wrap(null).should(() =>
    expect(
      store.subscriptionCount(),
      "the pane never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)",
    ).to.be.at.least(1),
  );
}

/** The clone on `CLONING_HOST` asks for the passphrase of the key at `KEY_ON_THE_HOST`. */
function theCloneAsksForAPassphrase(store: OperatorPromptStoreDouble, promptId = "prompt-1") {
  // The stream opens asynchronously after mount; a prompt raised before it does reaches nobody.
  waitForTheStreamToOpen(store);
  cy.then(() =>
    store.raise({
      promptId,
      daemonInstanceId: CLONING_HOST,
      subject: KEY_ON_THE_HOST,
    }),
  );
}

describe("Passphrase prompt during a session start", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("shows the passphrase dialog when the cloning host raises a prompt during a start", () => {
    // Given a start in flight against a host that is cloning
    const store = anOperatorPromptStore();
    mountStart(aCloningHost(store), { active: true });
    waitForTheStreamToOpen(store);

    // When that host asks for a key's passphrase
    theCloneAsksForAPassphrase(store);

    // Then the operator is asked, by host and by key
    dialog.root(CLONING_HOST).should("contain.text", CLONING_HOST);
    dialog.root(CLONING_HOST).should("contain.text", KEY_ON_THE_HOST);
  });

  it("subscribes to nothing and shows nothing while no start is in flight", () => {
    // Given a form with no start under way
    const store = anOperatorPromptStore();
    mountStart(aCloningHost(store), { active: false });

    // Then no prompt stream was opened — a screen nobody is starting from must cost no stream
    cy.then(() => expect(store.subscriptionCount()).to.equal(0));
    dialog.root(CLONING_HOST).should("not.exist");
  });

  it("sends the typed answer to the store, and nothing to the host itself", () => {
    // Given the dialog is open for a prompt
    const store = anOperatorPromptStore();
    const backend = aCloningHost(store);
    mountStart(backend, { active: true });
    theCloneAsksForAPassphrase(store);

    // When the operator types the passphrase
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store received exactly the passphrase, for that prompt, as that operator
    cy.wrap(null).should(() =>
      expect(store.answers()).to.deep.equal([
        {
          sessionToken: SESSION_TOKEN,
          daemonInstanceId: CLONING_HOST,
          promptId: "prompt-1",
          answer: PASSPHRASE,
          answerBytes: new TextEncoder().encode(PASSPHRASE),
        },
      ]),
    );
  });

  it("clears the dialog once the prompt is answered", () => {
    const store = anOperatorPromptStore();
    mountStart(aCloningHost(store), { active: true });
    theCloneAsksForAPassphrase(store);

    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    dialog.root(CLONING_HOST).should("not.exist");
  });

  it("clears the dialog when the operator cancels, without sending an answer", () => {
    const store = anOperatorPromptStore();
    mountStart(aCloningHost(store), { active: true });
    theCloneAsksForAPassphrase(store);

    dialog.cancel().click();

    dialog.root(CLONING_HOST).should("not.exist");
    cy.wrap(null).should(() => expect(store.answers(), "cancelling answers nothing").to.have.length(0));
  });

  it("clears the dialog when the start ends without the prompt being answered", () => {
    // Given a prompt on screen for a start that is then abandoned
    const store = anOperatorPromptStore();
    const backend = aCloningHost(store);
    mountStart(backend, { active: true });
    theCloneAsksForAPassphrase(store);
    dialog.root(CLONING_HOST).should("exist");

    // When the start is no longer in flight
    mountStart(backend, { active: false });

    // Then there is no dialog left asking for an answer nobody is waiting for
    dialog.root(CLONING_HOST).should("not.exist");
  });

  it("blocks the answer for a changed peer key until the operator confirms it twice", () => {
    // Given a start in flight, with the prompt's key changed since it was pinned
    const store = anOperatorPromptStore();
    mountStart(aCloningHost(store), { active: true });
    waitForTheStreamToOpen(store);
    cy.then(() =>
      store.raise({
        promptId: "prompt-1",
        daemonInstanceId: CLONING_HOST,
        subject: KEY_ON_THE_HOST,
        standing: HostKeyStanding.CHANGED,
        hostKeyFingerprint: THE_NEW_KEY,
      }),
    );

    // Then the dialog shows the change and the new key, and nothing can be sent yet
    byTestId("operator-prompt-key-changed").should("be.visible").and("contain.text", THE_NEW_KEY);
    dialog.submit().should("be.disabled");

    // When the operator confirms the change once
    byTestId("operator-prompt-confirm-key").click();

    // Then one confirmation releases nothing
    cy.wrap(null).should(() => expect(store.confirmations()).to.have.length(1));
    dialog.submit().should("be.disabled");

    // When they confirm it again, the store re-issues the prompt as matching — and the typed
    // passphrase goes to the store
    byTestId("operator-prompt-confirm-key").click();
    byTestId("operator-prompt-key-changed").should("not.exist");
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();
    cy.wrap(null).should(() =>
      expect(store.answers().map(({ answer }) => answer)).to.deep.equal([PASSPHRASE]),
    );
  });
});
