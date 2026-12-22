/**
 * Acceptance: NewSessionModal (n34) is a dialog — the project "+" opens it on the kind last started
 * from it (Orchestrator on first use), Close and Escape leave it without starting anything, and a
 * refusal is shown under the prompt with the typed text kept.
 *
 * In-memory ConnectRPC backend (`mountWithClients` + `anInMemoryRpcBackend`).
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (1–3)
 */

import { LAST_USED_KIND_KEY } from "../../src/lastUsedKind";
import { aKindStorage, aModalWorld, mountTheModal } from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

describe("NewSessionModal — the dialog", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("the \"+\" opens a dialog with Orchestrator preselected on first use", () => {
    // When
    mountTheModal(aModalWorld(), { kindStorage: aKindStorage() });

    // Then
    modal.dialog().should("have.attr", "role", "dialog").and("have.attr", "aria-modal", "true");
    modal.assertKindSelected("orchestrator");
  });

  it("the dialog preselects the kind last started from it", () => {
    // When
    mountTheModal(aModalWorld(), { kindStorage: aKindStorage({ [LAST_USED_KIND_KEY]: "shell" }) });

    // Then
    modal.assertKindSelected("shell");
  });

  it("a start remembers its kind for the next open", () => {
    // Given
    const storage = aKindStorage();
    mountTheModal(aModalWorld(), { kindStorage: storage });
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");

    // When
    modal.start();

    // Then
    cy.get("@onHandedOff").should("have.been.calledOnce");
    cy.wrap(storage).its("entries").its(LAST_USED_KIND_KEY).should("equal", "coding");
  });

  it("Close closes the dialog without starting anything", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.write("Plan the next stack");

    // When
    modal.close();

    // Then
    cy.get("@onClose").should("have.been.calledOnce");
    modal.assertNothingStarted(backend);
  });

  it("Escape closes the dialog without starting anything", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);

    // When
    modal.pressEscape();

    // Then
    cy.get("@onClose").should("have.been.calledOnce");
    modal.assertNothingStarted(backend);
  });

  it("a refusal is shown under the prompt and the prompt is kept", () => {
    // Given
    mountTheModal(aModalWorld({ startRefusal: "the project has no home worktree on this host" }));
    modal.write("Plan the next stack");

    // When
    modal.start();

    // Then
    modal.error().should("contain.text", "the project has no home worktree on this host");
    modal.box().should("have.value", "Plan the next stack");
    cy.get("@onHandedOff").should("not.have.been.called");
  });
});
