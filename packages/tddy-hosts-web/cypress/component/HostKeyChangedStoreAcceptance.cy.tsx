/**
 * Acceptance test: a peer's changed prompt key is shown, and answering it is released only by the
 * operator confirming the change twice (`#vault-prompt` 4/5).
 *
 * The serving daemon pins the key each peer publishes with its prompts. When a peer's prompt comes
 * with a different key, the store shows it as `CHANGED` with the new fingerprint, and refuses to
 * encrypt an answer under it until `ConfirmPeerHostKey` step 1 and step 2 — after which it shows the
 * prompt again as `MATCHES`. The dialog makes that visible: no passphrase can be sent until then.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-peer-relay.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostService, HostSshAgentSchema, ProbeOutcome, type HostSshAgent } from "tddy-client-web/gen/host_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostAddKeyAction } from "../../src/HostAddKeyAction";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { byTestId } from "../support/testIds";
import { hostAddKeyPage as addKey, hostPassphraseDialogPage } from "../support/pages/hostsScreenPage";

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

/** The daemon serving the page. */
const THIS_DAEMON = "workstation";
/** The peer whose agent the key is added to. */
const PEER = "mantas-udoo-ros";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";
const PASSPHRASE = "correct horse battery staple";
/** The key the peer publishes now, not the one pinned for it. */
const THE_NEW_KEY = "SHA256:3q2+7wAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

const dialog = {
  root: () => hostPassphraseDialogPage.root(PEER),
  input: hostPassphraseDialogPage.input,
  submit: hostPassphraseDialogPage.submit,
  keyChanged: () => byTestId("operator-prompt-key-changed"),
  confirmKey: () => byTestId("operator-prompt-confirm-key"),
};

function anEmptyAgent(): HostSshAgent {
  return create(HostSshAgentSchema, { outcome: ProbeOutcome.OK, reachable: true, keys: [] });
}

function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      ...aHostPromptFeed().handlers,
      addHostKey: () => new Promise(() => undefined),
    })
    .implement(store.service, store.handlers);
}

describe("A peer's changed prompt key", () => {
  it("a_changed_host_key_is_shown_and_released_only_by_two_confirmations", () => {
    // Given the operator adding a key on the peer, from localhost on the serving daemon's host
    const store = anOperatorPromptStore();
    cy.mountWithClients(<HostAddKeyAction instanceId={PEER} sshAgent={anEmptyAgent()} origin="http://localhost:8899" />, theServingDaemon(store), {
      daemons: [
        { instanceId: THIS_DAEMON, label: THIS_DAEMON },
        { instanceId: PEER, label: PEER },
      ],
      servingInstanceId: THIS_DAEMON,
    });
    addKey.addKey(PEER, KEY_PATH);
    cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
      expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
    );

    // When the peer asks for the passphrase under a key that is not the pinned one
    cy.then(() =>
      store.raise({
        promptId: "prompt-1",
        daemonInstanceId: PEER,
        subject: KEY_PATH,
        hostKeyFingerprint: THE_NEW_KEY,
        standing: HostKeyStanding.CHANGED,
      }),
    );

    // Then the dialog shows the change and the new key, and nothing can be sent yet
    dialog.keyChanged().should("be.visible").and("contain.text", THE_NEW_KEY);
    dialog.submit().should("be.disabled");

    // When the operator confirms the change once
    dialog.confirmKey().click();

    // Then it still cannot be sent: one confirmation releases nothing
    cy.wrap(null).should(() => expect(store.confirmations()).to.have.length(1));
    dialog.submit().should("be.disabled");

    // When the operator confirms it again, and answers
    dialog.confirmKey().click();
    dialog.keyChanged().should("not.exist");
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store was asked to release the new key in two steps, and only then answered
    cy.wrap(null).should(() => {
      expect(store.confirmations()).to.deep.equal([
        { daemonInstanceId: PEER, fingerprint: THE_NEW_KEY, step: 1 },
        { daemonInstanceId: PEER, fingerprint: THE_NEW_KEY, step: 2 },
      ]);
      expect(store.answers().map(({ daemonInstanceId, promptId, answer }) => ({ daemonInstanceId, promptId, answer }))).to.deep.equal([
        { daemonInstanceId: PEER, promptId: "prompt-1", answer: PASSPHRASE },
      ]);
    });
  });
});
