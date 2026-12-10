/**
 * Acceptance: while a start from the New session modal is in flight, the modal mounts the
 * existing start passphrase prompt for the host doing the start — the same slot the
 * create-session form mounts (`StartPassphrasePrompt`, filled by the host application) — so a
 * clone that needs an SSH-key passphrase can be answered from the modal instead of stalling
 * invisibly for the prompt's lifetime. No second dialog or prompt path is added.
 *
 * Feature: docs/ft/daemon/clone-ssh-passphrase.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { SessionService, StartSessionResponseSchema, type StartSessionResponse } from "tddy-client-web/gen/session_pb";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { NewSessionModal } from "../../src/NewSessionModal";
import { StartPassphraseProvider, type StartPassphrasePromptProps } from "../../src/StartPassphrasePrompt";
import { aKindStorage, aModalWorld, MODAL_HOSTS, MODAL_PROJECT, STARTED_SESSION, WORKSTATION } from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

/** The host application's prompt slot, recording what the modal asks it to show. */
function ARecordingPrompt({ instanceId, active, sessionToken }: StartPassphrasePromptProps): React.ReactElement {
  return (
    <div
      data-testid="recorded-passphrase-prompt"
      data-instance-id={instanceId}
      data-active={String(active)}
      data-has-token={String(sessionToken !== "")}
    />
  );
}

describe("NewSessionModal — the start passphrase prompt", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("mounts the prompt for the starting host only while a start is in flight", () => {
    // Given a start that stays in flight until the spec releases it
    let releaseStart: (value: StartSessionResponse) => void = () => undefined;
    const backend = aModalWorld();
    backend.onUnary(
      SessionService.method.startSession,
      () =>
        new Promise<StartSessionResponse>((resolve) => {
          releaseStart = resolve;
        }),
    );
    cy.mountWithClients(
      <StartPassphraseProvider prompt={ARecordingPrompt}>
        <NewSessionModal
          projectId={MODAL_PROJECT}
          daemonInstanceId={WORKSTATION}
          sessionToken="tok-modal"
          onStarted={cy.stub().as("onStarted")}
          onClose={cy.stub().as("onClose")}
          onMoreOptions={cy.stub().as("onMoreOptions")}
          kindStorage={aKindStorage()}
        />
      </StartPassphraseProvider>,
      backend,
      { clients: aClientsPortDouble(backend, { daemons: MODAL_HOSTS }) },
    );
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");

    // Then the prompt is mounted but not listening before the start
    cy.get("[data-testid='recorded-passphrase-prompt']").should("have.attr", "data-active", "false");

    // When the start is sent and stays in flight
    modal.start();

    // Then the prompt is mounted, active, for the host doing the start
    cy.get("[data-testid='recorded-passphrase-prompt']")
      .should("have.attr", "data-instance-id", WORKSTATION)
      .and("have.attr", "data-active", "true")
      .and("have.attr", "data-has-token", "true");

    // When the start lands, the prompt settles with it
    cy.then(() => releaseStart(create(StartSessionResponseSchema, { sessionId: STARTED_SESSION })));
    cy.get("@onStarted").should("have.been.calledOnce");
    cy.get("[data-testid='recorded-passphrase-prompt']").should("have.attr", "data-active", "false");
  });
});
