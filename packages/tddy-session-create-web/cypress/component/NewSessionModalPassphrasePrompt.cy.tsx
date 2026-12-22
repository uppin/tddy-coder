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
import { SessionService, StartSessionEventSchema, StartSessionResponseSchema } from "tddy-client-web/gen/session_pb";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { NewSessionModal } from "../../src/NewSessionModal";
import { HandedOffStartsProvider } from "../../src/handedOffStarts";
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
    // Given a streamed start that stays in flight until the spec releases it
    let releaseStart: () => void = () => undefined;
    const held = new Promise<void>((resolve) => {
      releaseStart = resolve;
    });
    const backend = aModalWorld();
    backend.implement(SessionService, {
      streamStartSession: async function* (request) {
        await held;
        yield create(StartSessionEventSchema, {
          event: { case: "started", value: { taskId: "start-task-modal", daemonInstanceId: request.daemonInstanceId } },
        });
        yield create(StartSessionEventSchema, {
          event: { case: "result", value: create(StartSessionResponseSchema, { sessionId: STARTED_SESSION }) },
        });
      },
    });
    cy.mountWithClients(
      <StartPassphraseProvider prompt={ARecordingPrompt}>
        <HandedOffStartsProvider>
        <NewSessionModal
          projectId={MODAL_PROJECT}
          daemonInstanceId={WORKSTATION}
          sessionToken="tok-modal"
          onHandedOff={cy.stub().as("onHandedOff")}
          onNotice={cy.stub().as("onNotice")}
          onClose={cy.stub().as("onClose")}
          onMoreOptions={cy.stub().as("onMoreOptions")}
          kindStorage={aKindStorage()}
        />
        </HandedOffStartsProvider>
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
    cy.then(() => releaseStart());
    cy.get("@onHandedOff").should("have.been.calledOnce");
    cy.get("[data-testid='recorded-passphrase-prompt']").should("have.attr", "data-active", "false");
  });
});
