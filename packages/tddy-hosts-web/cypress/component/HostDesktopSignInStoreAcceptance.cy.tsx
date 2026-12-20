/**
 * Acceptance test: a host desktop's sign-in is answered through the serving daemon's prompt store
 * (`#vault-prompt` 4/5).
 *
 * The desktop's host raises a `DESKTOP_CREDENTIALS` question; the serving daemon follows that host's
 * prompts and shows the question in the operator's store feed. The form sends the credential to the
 * store in plaintext over the local link — the serving daemon encrypts it for the host — so the page
 * neither encrypts it nor answers the host directly.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-peer-relay.md
 */

// The app's stylesheet, so the sign-in dialog stacks above the "Connecting…" overlay as in the app.
import "tddy-ui-web/theme.css";
import { create, fromBinary } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HostPromptKind, HostRemoteDesktopSchema, HostService, ProbeOutcome } from "tddy-client-web/gen/host_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import { DesktopAuthMethod, DesktopCredentialAnswerSchema, ScreenSharingService } from "tddy-client-web/gen/screen_sharing_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostRowRemoteDesktop } from "../../src/HostRowRemoteDesktop";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { hostDesktopPage, hostDesktopSignInPage } from "../support/pages/hostsScreenPage";

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

/** The daemon serving the page. */
const THIS_DAEMON = "workstation";
/** The peer whose desktop the operator opens. */
const HOST = "workstation-1";
const DAEMONS = [
  { instanceId: THIS_DAEMON, label: THIS_DAEMON },
  { instanceId: HOST, label: HOST },
];
const THE_DESKTOP = "Desktop (127.0.0.1:5900)";
const THE_QUESTION = "prompt-desktop-credentials-1";
const HOST_KEY_FINGERPRINT = "SHA256:ZLBiCcwTvIcQUyRnvSHhpsdgWLLLZtWbBAPtgWNBpAg";
const THE_PASSWORD = "correct horse battery staple";

function aReachableVnc() {
  return create(HostRemoteDesktopSchema, {
    outcome: ProbeOutcome.OK,
    protocol: 1,
    canBridge: true,
    desktopReachable: true,
    port: 5900,
  });
}

/** The serving daemon: its prompt store, and a desktop start that waits on its sign-in. */
function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      ...aHostPromptFeed().handlers,
      answerHostPrompt: async () => ({ accepted: true, rejectionReason: "" }),
    })
    .implement(ScreenSharingService, {
      listHostTargets: async () => ({ targets: [] }),
      addHostTarget: async () => ({ targetId: "target-host-desktop-1" }),
      inspectHostDesktop: async () => ({ offered: [DesktopAuthMethod.VNC_PASSWORD], unsupportedVncTypes: [], remembered: false }),
      startHostStream: () => new Promise(() => undefined),
      stopHostStream: async () => ({ ok: true }),
    })
    .implement(store.service, store.handlers);
}

describe("Host desktop sign-in through the prompt store", () => {
  beforeEach(() => {
    cy.viewport(1200, 800);
    cy.clearLocalStorage();
  });

  it("a_desktops_credentials_prompt_is_answered_through_the_store", () => {
    // Given the dashboard opened at localhost on the serving daemon's host, watching Web Crypto
    const store = anOperatorPromptStore();
    const backend = theServingDaemon(store);
    cy.mountWithClients(<HostRowRemoteDesktop instanceId={HOST} readings={[aReachableVnc()]} />, backend, {
      daemons: DAEMONS,
      servingInstanceId: THIS_DAEMON,
    });
    cy.window().then((win) => {
      cy.spy(win.crypto.subtle, "encrypt").as("encrypt");
      cy.spy(win.crypto.subtle, "importKey").as("importKey");
    });

    // When the operator opens the peer's desktop, and the peer asks for its credentials
    hostDesktopPage.connect(HOST).click();
    cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
      expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
    );
    cy.then(() =>
      store.raise({
        promptId: THE_QUESTION,
        daemonInstanceId: HOST,
        kind: HostPromptKind.DESKTOP_CREDENTIALS,
        subject: THE_DESKTOP,
        hostKeyFingerprint: HOST_KEY_FINGERPRINT,
        standing: HostKeyStanding.MATCHES,
      }),
    );
    hostDesktopSignInPage.root(HOST).should("be.visible");
    hostDesktopSignInPage.password().type(THE_PASSWORD);
    hostDesktopSignInPage.submit().click();

    // Then the store received the credential in plaintext, for the peer's question …
    cy.wrap(null).should(() => {
      expect(store.answers().map(({ daemonInstanceId, promptId }) => ({ daemonInstanceId, promptId }))).to.deep.equal([
        { daemonInstanceId: HOST, promptId: THE_QUESTION },
      ]);
      const credential = fromBinary(DesktopCredentialAnswerSchema, store.answers()[0].answerBytes);
      expect({ method: credential.method, password: credential.password }).to.deep.equal({
        method: DesktopAuthMethod.VNC_PASSWORD,
        password: THE_PASSWORD,
      });
    });
    // … and the page neither encrypted it nor answered the host itself
    cy.get("@encrypt").should("not.have.been.called");
    cy.get("@importKey").should("not.have.been.called");
    cy.wrap(backend).should((b: InMemoryRpcBackend) =>
      expect(b.callsTo(HostService.method.answerHostPrompt)).to.have.length(0),
    );
  });
});
