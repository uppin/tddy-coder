/**
 * Acceptance: the **Debug tools** section of the daemon settings screen (`#app-debug` n1).
 *
 * The section exists only on a daemon hosting a project that matches the URL list. Switching the
 * tools on reveals the list (seeded with the canonical remotes); switching them off hides it but
 * keeps it in what is saved. Uses the in-memory `DaemonConfigService`, never `cy.intercept`.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md (§ The Settings section).
 */

import {
  aDaemonWithDebugTools,
  CANONICAL_REMOTES,
  theDebugToolsSection,
} from "../support/drivers/daemonSettingsDebugToolsDriver";

const A_FORK = "github.com/a-fork/tddy-coder";

/** The trail's two fixture entries, as the section renders them: who, what, window, outcome. */
const AUDIT_ROWS = [
  "mantas — grant",
  "claude-cli (agent) — AttachWindow (window-7) — refused: the tools are off",
];

describe("Daemon settings — Debug tools", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("renders the section only on a daemon hosting a matching project", () => {
    // Given a daemon hosting tddy-coder, the section is there and names the project
    theDebugToolsSection(aDaemonWithDebugTools({ enabled: false, eligible: true }))
      .mount()
      .expectRendered()
      .expectNamesEligibleProject("tddy-coder");

    // Given a daemon with no matching project, there is no section at all
    theDebugToolsSection(aDaemonWithDebugTools({ enabled: true, eligible: false }))
      .mount()
      .expectNotRendered();
  });

  it("switching the tools on reveals the seeded URL list", () => {
    // Given an eligible daemon with the tools off
    const section = theDebugToolsSection(aDaemonWithDebugTools({ enabled: false, eligible: true })).mount();

    // When the operator switches them on
    section.switchOn();

    // Then the canonical remotes are listed
    section.expectUrlList(CANONICAL_REMOTES);
  });

  it("saves an edited URL list through UpdateConfig", () => {
    // Given an eligible daemon with the tools on
    const backend = aDaemonWithDebugTools({ enabled: true, eligible: true });
    const section = theDebugToolsSection(backend).mount();

    // When the operator adds a fork and saves
    section.addUrl(A_FORK).save();

    // Then the daemon is asked to keep the tools on with the edited list
    section.expectLastUpdate({ enabled: true, projectUrls: [...CANONICAL_REMOTES, A_FORK] });
  });

  it("switching the tools off hides the list but keeps it in the update", () => {
    // Given an eligible daemon with the tools on
    const backend = aDaemonWithDebugTools({ enabled: true, eligible: true });
    const section = theDebugToolsSection(backend).mount();
    section.expectUrlList(CANONICAL_REMOTES);

    // When the operator switches them off and saves
    section.switchOff().expectUrlListHidden().save();

    // Then the list is still sent, so switching back on needs no retyping
    section.expectLastUpdate({ enabled: false, projectUrls: CANONICAL_REMOTES });
  });

  it("lists the audit trail: who, what, which window and the outcome", () => {
    // Given an eligible daemon whose audit trail holds a grant the operator made and an attach an
    // agent's token was refused with its reason
    const section = theDebugToolsSection(aDaemonWithDebugTools({ enabled: true, eligible: true })).mount();

    // Then the entries are listed with who, what, which window and the outcome
    section.expectAuditRows(AUDIT_ROWS);
  });

  it("re-reads the audit trail after a save", () => {
    // Given an eligible daemon whose audit trail the screen has already read
    const section = theDebugToolsSection(aDaemonWithDebugTools({ enabled: true, eligible: true })).mount();
    section.expectAuditRows(AUDIT_ROWS);

    // When the operator saves
    // Then the screen asks the daemon for the trail again
    section.saveAndExpectTheTrailReread();
  });
});
