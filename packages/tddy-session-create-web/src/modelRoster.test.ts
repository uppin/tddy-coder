/**
 * Unit tests for NewSessionModal's harness ↔ model roster (n34): each harness is offered only the
 * model family it runs — AGENTS.md § *Agents and models* — and Composer only when chosen.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (8)
 */

import { describe, expect, it } from "bun:test";
import {
  CURSOR_ROSTER_MODEL,
  offersComposerChoice,
  rosterDefaultModel,
  rosterModels,
  type RosterModel,
} from "./modelRoster";

function aModel(id: string): RosterModel {
  return { id, label: id };
}

const ids = (models: readonly RosterModel[]) => models.map((m) => m.id);

/** What a host can serve for any agent: every family at once. */
const EVERY_FAMILY = [
  aModel("opus"),
  aModel("sonnet"),
  aModel("haiku"),
  aModel("fable"),
  aModel("claude-opus-5"),
  aModel("claude-4.6-sonnet-medium-thinking"),
  aModel("gpt-5.3-codex"),
  aModel("glm-5.2"),
  aModel("composer-2.5"),
  aModel("muse-spark-1.3"),
];

const NO_COMPOSER = { composer: false };

describe("rosterModels", () => {
  it("Claude Code is offered only Claude models", () => {
    // When / Then
    expect(ids(rosterModels("claude-cli", EVERY_FAMILY, NO_COMPOSER))).toEqual([
      "opus",
      "sonnet",
      "haiku",
      "fable",
      "claude-opus-5",
      "claude-4.6-sonnet-medium-thinking",
    ]);
  });

  it("Codex is offered only GPT models", () => {
    // When / Then
    expect(ids(rosterModels("codex-cli", EVERY_FAMILY, NO_COMPOSER))).toEqual(["gpt-5.3-codex"]);
  });

  it("Cursor is offered glm-5p3-flash first and every served GLM model, whether or not it was served", () => {
    // When / Then
    expect(ids(rosterModels("cursor-cli", EVERY_FAMILY, NO_COMPOSER))).toEqual([CURSOR_ROSTER_MODEL.id, "glm-5.2"]);
  });

  it("Cursor lists glm-5p3-flash once when the host serves it too", () => {
    // Given
    const served = [aModel("glm-5p3-flash"), aModel("composer-2.5")];

    // When / Then
    expect(ids(rosterModels("cursor-cli", served, NO_COMPOSER))).toEqual(["glm-5p3-flash"]);
  });

  it("Cursor adds the served Composer models only when Composer is chosen", () => {
    // When / Then
    expect(ids(rosterModels("cursor-cli", EVERY_FAMILY, { composer: true }))).toEqual([
      CURSOR_ROSTER_MODEL.id,
      "glm-5.2",
      "composer-2.5",
    ]);
  });

  it("an agent the roster does not name keeps every model it serves", () => {
    // When / Then
    expect(ids(rosterModels("muse-cli", EVERY_FAMILY, NO_COMPOSER))).toEqual(ids(EVERY_FAMILY));
  });
});

describe("rosterDefaultModel", () => {
  it("Cursor defaults to glm-5p3-flash, not the Composer its spec serves as default", () => {
    // When / Then
    expect(rosterDefaultModel("cursor-cli", "composer-2.5")).toBe("glm-5p3-flash");
  });

  it("Claude Code keeps its served default", () => {
    // When / Then
    expect(rosterDefaultModel("claude-cli", "opus")).toBe("opus");
  });

  it("an agent the roster does not name keeps its served default", () => {
    // When / Then
    expect(rosterDefaultModel("muse-cli", "muse-spark-1.3")).toBe("muse-spark-1.3");
  });
});

describe("offersComposerChoice", () => {
  it("only Cursor offers the Composer choice", () => {
    // When / Then
    expect(["claude-cli", "codex-cli", "cursor-cli", "muse-cli"].map(offersComposerChoice)).toEqual([
      false,
      false,
      true,
      false,
    ]);
  });
});
