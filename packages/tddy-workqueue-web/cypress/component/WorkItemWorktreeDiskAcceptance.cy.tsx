/**
 * Acceptance (n26): a queue row shows its worktree's latest cached size and the free space of the
 * filesystem that worktree lives on — and nothing for an item never measured.
 *
 * Test id: `work-item-worktree-disk-<itemId>`.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md
 */

import React from "react";
import { WorkItemWorktreeDisk, WorkItemWorktreeDiskContext, type ItemWorktreeDisk } from "../../src";

const GIB = 1024n * 1024n * 1024n;

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

function mountRowsWith(disks: Record<string, ItemWorktreeDisk>) {
  cy.mount(
    <WorkItemWorktreeDiskContext.Provider value={new Map(Object.entries(disks))}>
      <WorkItemWorktreeDisk itemId="n2" />
      <WorkItemWorktreeDisk itemId="n3" />
    </WorkItemWorktreeDiskContext.Provider>,
  );
}

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("the row shows its worktree's size and the free space beside it", () => {
  // When
  mountRowsWith({
    n2: {
      diskBytes: 3n * GIB,
      filesystemFreeBytes: 95n * GIB,
      filesystemTotalBytes: 926n * GIB,
      calculatedAtUnixMs: Date.now(),
    },
  });

  // Then
  byTestId("work-item-worktree-disk-n2")
    .should("have.attr", "data-disk-bytes", String(3n * GIB))
    .and("have.attr", "data-free-bytes", String(95n * GIB))
    .and("contain.text", "3 GB")
    .and("contain.text", "95 GB free");
});

it("a worktree whose free space is unknown shows its size alone", () => {
  // When
  mountRowsWith({
    n2: { diskBytes: 3n * GIB, filesystemFreeBytes: 0n, filesystemTotalBytes: 0n, calculatedAtUnixMs: Date.now() },
  });

  // Then
  byTestId("work-item-worktree-disk-n2").should("contain.text", "3 GB").and("not.contain.text", "free");
});

it("an item never measured shows nothing", () => {
  // When
  mountRowsWith({
    n2: { diskBytes: 3n * GIB, filesystemFreeBytes: 95n * GIB, filesystemTotalBytes: 926n * GIB, calculatedAtUnixMs: Date.now() },
  });

  // Then
  cy.get('[data-testid="work-item-worktree-disk-n3"]').should("not.exist");
});

it("a row whose worktree is running low on space is marked", () => {
  // When
  mountRowsWith({
    n2: {
      diskBytes: 3n * GIB,
      filesystemFreeBytes: 20n * GIB,
      filesystemTotalBytes: 926n * GIB,
      calculatedAtUnixMs: Date.now(),
    },
  });

  // Then
  byTestId("work-item-worktree-disk-n2")
    .should("have.attr", "data-low", "true")
    .and("contain.text", "low");
});

it("a row whose worktree's free space is unknown is never marked low", () => {
  // When
  mountRowsWith({
    n2: { diskBytes: 3n * GIB, filesystemFreeBytes: 0n, filesystemTotalBytes: 0n, calculatedAtUnixMs: Date.now() },
  });

  // Then
  byTestId("work-item-worktree-disk-n2").should("not.have.attr", "data-low");
});
