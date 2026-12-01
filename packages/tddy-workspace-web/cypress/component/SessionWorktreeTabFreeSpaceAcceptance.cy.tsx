/**
 * Acceptance (n26): the session inspector's Worktree tab shows, beside the worktree's size, the
 * free space of the filesystem that worktree lives on — measured there, so a target session's tab
 * shows the target's disk — and nothing invented when the free space is unknown.
 *
 * Test id: `session-worktree-free-space`.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  WorktreeRowSchema,
  WorktreeService,
  WorktreeSizeStatus,
  WorktreeStatsEventSchema,
  WorktreeSyncStateSchema,
} from "tddy-client-web/gen/worktree_pb";
import { SessionWorktreeTab } from "../../src/worktrees/SessionWorktreeTab";

const REPO_PATH = "/home/coder/repos/demo/.worktrees/feat-x";
const GIB = 1024n * 1024n * 1024n;

function aCachedRowWithFreeSpace(freeBytes: bigint, totalBytes: bigint) {
  return create(WorktreeRowSchema, {
    path: REPO_PATH,
    branchLabel: "feat/x",
    diskBytes: 3n * GIB,
    sizeStatus: WorktreeSizeStatus.CACHED,
    sizeCalculatedAtUnixMs: BigInt(Date.now()),
    filesystemFreeBytes: freeBytes,
    filesystemTotalBytes: totalBytes,
  });
}

function mountTabStreaming(row: ReturnType<typeof aCachedRowWithFreeSpace>) {
  const backend = anInMemoryRpcBackend().implement(WorktreeService, {
    streamWorktreeStats: async function* () {
      yield create(WorktreeStatsEventSchema, { snapshot: [row] });
      await new Promise<never>(() => undefined);
    },
    getWorktreeSyncState: async () => create(WorktreeSyncStateSchema, { branch: "feat/x" }),
  });
  cy.mountWithClients(
    <SessionWorktreeTab
      client={createClient(WorktreeService, backend.transport())}
      sessionToken="fake-token"
      projectId="proj-free"
      sessionId="sess-free-1"
      repoPath={REPO_PATH}
    />,
    backend,
  );
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

it("shows the free space of the worktree's filesystem beside its size", () => {
  // When
  mountTabStreaming(aCachedRowWithFreeSpace(95n * GIB, 926n * GIB));

  // Then
  byTestId("session-worktree-size").should("have.text", "3 GB");
  byTestId("session-worktree-free-space").should("have.text", "95 GB free of 926 GB");
});

it("says the free space is unknown rather than showing zero", () => {
  // When
  mountTabStreaming(aCachedRowWithFreeSpace(0n, 0n));

  // Then
  byTestId("session-worktree-size").should("have.text", "3 GB");
  byTestId("session-worktree-free-space").should("have.text", "Unknown");
});

it("marks the free space as low below 25 GB so the operator sees before starting more work there", () => {
  // When
  mountTabStreaming(aCachedRowWithFreeSpace(20n * GIB, 926n * GIB));

  // Then
  byTestId("session-worktree-free-space")
    .should("have.attr", "data-low", "true")
    .and("have.text", "20 GB free of 926 GB");
});

it("does not mark free space it does not know as low", () => {
  // When
  mountTabStreaming(aCachedRowWithFreeSpace(0n, 0n));

  // Then
  byTestId("session-worktree-free-space").should("not.have.attr", "data-low");
});
