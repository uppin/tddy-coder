/**
 * Acceptance: NewSessionModal (n34) offers each harness only the model family it runs — AGENTS.md
 * § *Agents and models* — whatever its agent serves: Claude models in Claude Code, GPT in Codex,
 * GLM in Cursor (glm-5p3-flash always, as the default), Composer only once chosen. An agent the
 * roster does not name keeps what it serves. Every agent in this world serves a mix of families.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (8)
 */

import { aModalWorld, mountTheModal } from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

describe("NewSessionModal — the model roster", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    mountTheModal(aModalWorld());
  });

  it("Claude Code is offered only Claude models", () => {
    // Given
    modal.chooseKind("coding");

    // When
    modal.chooseAgent("claude-cli");

    // Then
    modal.offeredModels().should("deep.equal", ["opus", "sonnet"]);
  });

  it("Codex is offered only GPT models", () => {
    // Given
    modal.chooseKind("coding");

    // When
    modal.chooseAgent("codex-cli");

    // Then
    modal.offeredModels().should("deep.equal", ["gpt-5.3-codex"]);
  });

  it("Cursor is offered GLM models and glm-5p3-flash by default", () => {
    // Given
    modal.chooseKind("coding");

    // When
    modal.chooseAgent("cursor-cli");

    // Then
    modal.offeredModels().should("deep.equal", ["glm-5p3-flash", "glm-5.2"]);
    modal.modelSelect().should("have.value", "glm-5p3-flash");
  });

  it("Cursor offers Composer only after Use Composer is ticked", () => {
    // Given
    modal.chooseKind("coding");
    modal.chooseAgent("cursor-cli");

    // When
    modal.useComposer();

    // Then
    modal.offeredModels().should("deep.equal", ["glm-5p3-flash", "glm-5.2", "composer-2.5"]);
  });

  it("an agent the roster does not name keeps every model it serves", () => {
    // Given
    modal.chooseKind("coding");

    // When
    modal.chooseAgent("muse-cli");

    // Then
    modal.offeredModels().should("deep.equal", ["muse-spark-1.3", "opus"]);
  });
});
