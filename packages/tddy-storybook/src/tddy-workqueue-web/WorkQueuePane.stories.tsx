import React, { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react";
import { create } from "@bufbuild/protobuf";
import { SessionEntrySchema } from "tddy-client-web/gen/session_pb";
import { SESSION_INDICATOR_DOT_STYLES, SessionIndicatorState, sessionNotificationRegistry } from "tddy-session-web";
import { Button } from "tddy-ui-web";
import {
  AutomationsSection,
  HostsRosterSection,
  LandPropagateContext,
  PendingWaitsIndicator,
  WorkItemLinksContext,
  WorkItemList,
  WorkQueueStatusBar,
  WorkQueueToolbar,
  type RosterHostRowView,
  type SessionActivity,
  type WorkItem,
  type WorkItemLinks,
} from "tddy-workqueue-web";

/**
 * The whole Work queue pane as the session sidebar shows it, composed from the same sections
 * `SessionWorkQueueTab` mounts (Hosts → pending waits → Automations → queue → Land wave), fed with
 * static data. Reproduces the operator's screenshot of 2026-12-31 — host names anonymised — as the
 * baseline for the Work Queue revamp.
 */

const NOW = Date.UTC(2026, 11, 31, 6, 14);
const HOUR = 60 * 60 * 1000;
const GIB = 1024 ** 3;
const NO_OPS = { start: false, stop: false, setShutdown: false, extendShutdown: false, cancelShutdown: false };
const ALL_OPS = { start: true, stop: true, setShutdown: true, extendShutdown: true, cancelShutdown: true };

const daemonHost = (hostId: string, label: string, overrides: Partial<RosterHostRowView> = {}): RosterHostRowView => ({
  hostId,
  label,
  kind: "daemon",
  manual: true,
  viaSessionIds: [],
  reachable: true,
  unreachableReason: "",
  power: "unknown",
  shutdownAtUnixMs: null,
  operations: NO_OPS,
  runningTask: null,
  disk: null,
  diskNeedsNewerDaemon: false,
  ...overrides,
});

const HOSTS: RosterHostRowView[] = [
  daemonHost("laptop-01", "laptop-01", {
    manual: false,
    viaSessionIds: Array.from({ length: 24 }, (_, i) => `sess-${i}`),
    disk: { freeBytes: 54 * GIB, totalBytes: 926.4 * GIB, low: false, observedUnixMs: NOW - 60_000 },
  }),
  daemonHost("board-a", "board-a (this daemon)"),
  daemonHost("board-b", "board-b (this daemon)"),
  daemonHost("remote-dev", "remote-dev (Coder)", {
    kind: "coder",
    power: "running",
    shutdownAtUnixMs: NOW + 11 * HOUR,
    operations: ALL_OPS,
    disk: { freeBytes: 166.3 * GIB, totalBytes: 254.9 * GIB, low: false, observedUnixMs: NOW - 60_000 },
  }),
];

const WAITS = [
  {
    waitId: "w-1",
    ownerSessionId: "orchestrator",
    watchIds: ["watch-1", "watch-2"],
    sessionIds: [],
    kinds: ["pr-checks"],
    startedAtUnixMs: NOW - 7 * 60_000,
    deadlineUnixMs: NOW + 53 * 60_000,
  },
];

function item(itemId: string, title: string, overrides: Partial<WorkItem> = {}): WorkItem {
  return {
    itemId,
    title,
    description: "",
    branchSuggestion: null,
    branch: `feat/${itemId}`,
    sessionId: `sess-${itemId}`,
    parents: [],
    prStatus: null,
    childState: null,
    childRecipe: "tdd",
    internalStatus: null,
    displayOrder: null,
    pr: null,
    linkedSessions: [],
    labels: [],
    badges: [],
    files: [],
    ...overrides,
  };
}

const DONE = { kind: "done", note: null, source: "" };
const MERGED = { kind: "merged", note: null, source: "" };

const NODES: WorkItem[] = [
  item("plan", "Plan: Bazel build for the Rust workspace", { internalStatus: DONE, displayOrder: 0 }),
  item("b1", "build(bazel): add the crate_universe repin", { internalStatus: MERGED, displayOrder: 1 }),
  item("b2", "build(bazel): build every crate with rules_rust", { internalStatus: MERGED, parents: ["b1"], displayOrder: 2 }),
  item("b3", "build(bazel): binaries staged into target/debug", { internalStatus: MERGED, parents: ["b2"], displayOrder: 3 }),
  item("b4", "build(bazel): bazel-test.sh behind ./test", { internalStatus: MERGED, parents: ["b3"], displayOrder: 4 }),
  item("b5", "build(bazel): lint through bazel-lint.sh", { internalStatus: MERGED, parents: ["b4"], displayOrder: 5 }),
  item("b6", "build(bazel): web packages under rules_js", { internalStatus: MERGED, parents: ["b5"], displayOrder: 6 }),
  item("b7", "build(bazel): CI runs the Bazel checks", { internalStatus: MERGED, parents: ["b6"], displayOrder: 7 }),
];

const CONNECTORS = [
  { kind: "line" as const, from: "b1", to: "b2" },
  { kind: "line" as const, from: "b2", to: "b3" },
  { kind: "line" as const, from: "b3", to: "b4" },
  { kind: "line" as const, from: "b4", to: "b5" },
  { kind: "line" as const, from: "b5", to: "b6" },
  { kind: "line" as const, from: "b6", to: "b7" },
  { kind: "dependency" as const, from: "b1", to: "b3" },
  { kind: "dependency" as const, from: "b1", to: "b4" },
  { kind: "dependency" as const, from: "b1", to: "b5" },
  { kind: "dependency" as const, from: "b1", to: "b7" },
];

// The sessions behind the items: finished items' sessions have exited (grey); with PRs known, the
// open PR's session is working (green, pulsing) and the draft's needs input (yellow).
const LIVE: Record<string, { working?: boolean; needsInput?: boolean }> = {
  "sess-b6": { working: true },
  "sess-b7": { needsInput: true },
};
const SESSIONS = Object.fromEntries(
  NODES.map((n) => {
    const live = LIVE[`sess-${n.itemId}`];
    return [
      `sess-${n.itemId}`,
      create(SessionEntrySchema, {
        sessionId: `sess-${n.itemId}`,
        isActive: Boolean(live),
        pendingElicitation: Boolean(live?.needsInput),
        status: live ? "active" : "exited",
      }),
    ];
  }),
);
const renderSessionActivity = (sessionId: string, paint: (activity: SessionActivity | null) => React.ReactNode) => {
  const session = SESSIONS[sessionId];
  if (!session) return paint(null);
  if (LIVE[sessionId]?.working) sessionNotificationRegistry.recordActivity(sessionId, Date.now());
  return <SessionIndicatorState session={session}>{paint}</SessionIndicatorState>;
};

/** The PR each build item opened: most merged, the last two still open — one ready with checks
 * running, one a draft with a failing check. */
const PR_BY_ITEM: Record<string, { number: number; state: string }> = {
  b1: { number: 1581, state: "merged" },
  b2: { number: 1584, state: "merged" },
  b3: { number: 1590, state: "merged" },
  b4: { number: 1597, state: "merged" },
  b5: { number: 1602, state: "merged" },
  b6: { number: 1611, state: "open" },
  b7: { number: 1619, state: "draft" },
};
const PR_RESOLUTIONS = Object.fromEntries(
  NODES.filter((n) => PR_BY_ITEM[n.itemId]).map((n) => [
    n.branch!,
    {
      branch: n.branch!,
      pr: {
        exists: true,
        number: BigInt(PR_BY_ITEM[n.itemId].number),
        url: `https://github.com/example/repo/pull/${PR_BY_ITEM[n.itemId].number}`,
        state: PR_BY_ITEM[n.itemId].state,
      },
      session: { exists: true, sessionId: n.sessionId, isActive: false },
    },
  ]),
) as never;
const noopLink = () => undefined;
const PR_LINKS: WorkItemLinks = {
  sessions: [],
  errorByItemId: {},
  onAssignPr: noopLink,
  onUnassignPr: noopLink,
  onLinkSession: noopLink,
  onUnlinkSession: noopLink,
  onSetLabels: noopLink,
  onClearBadge: noopLink,
  checksByItemId: {
    b5: { running: 0, failed: 0, succeeded: 9, runs: [] },
    b6: { running: 2, failed: 0, succeeded: 7, runs: [] },
    b7: { running: 0, failed: 1, succeeded: 8, runs: [] },
  },
};

/** With PRs known, the items whose PRs are still open are not finished: no explicit status. */
const NODES_WITH_OPEN_PRS: WorkItem[] = NODES.map((n) =>
  PR_BY_ITEM[n.itemId] && PR_BY_ITEM[n.itemId].state !== "merged" ? { ...n, internalStatus: null } : n,
);

const LAND_PROPAGATE = { propagate: () => undefined, refusals: {}, propagating: new Set<string>() };
const noop = () => undefined;

const HOSTS_SECTION = {
  hosts: HOSTS,
  candidates: [],
  nowUnixMs: NOW,
  error: null,
  onAdd: noop,
  onRemove: noop,
  onStart: noop,
  onStop: noop,
  onExtend: noop,
  onCancelShutdown: noop,
  renderTaskOutput: () => null,
};

/** A roster with a host coming up and one powered down: the bar's yellow indicator and stopped count. */
const HOSTS_WITH_A_START: RosterHostRowView[] = [
  ...HOSTS.slice(0, 3),
  { ...HOSTS[3], power: "starting", shutdownAtUnixMs: null, runningTask: { taskId: "t-1", daemonInstanceId: "laptop-01", kind: "host_start" } },
  daemonHost("ci-runner", "ci-runner (VM)", { kind: "vm", power: "stopped", operations: ALL_OPS }),
];

interface PaneProps {
  /** `current` is the pane as it reads today; `revamp` is the design being iterated on. */
  variant: "current" | "revamp";
  hosts?: RosterHostRowView[];
  /** Whether the items' PRs and checks are known — the screenshot's rows showed none. */
  prs?: boolean;
}

function WorkQueuePane({ variant, hosts = HOSTS, prs = false }: PaneProps) {
  // The revamp hides the PR-stack relations until asked for; the screenshot's pane drew them.
  const [showRelations, setShowRelations] = useState(variant === "current");
  return (
    <div className="flex h-svh w-full flex-col bg-background">
      <style>{SESSION_INDICATOR_DOT_STYLES}</style>
      <div className="flex flex-shrink-0 items-center justify-between border-b border-border px-3 py-2">
        <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">Work queue</span>
        <Button variant="ghost" size="icon-sm" aria-label="Close">
          <span aria-hidden className="text-base leading-none">×</span>
        </Button>
      </div>
      {variant === "revamp" && (
        <WorkQueueStatusBar
          hosts={{ ...HOSTS_SECTION, hosts }}
          automations={{ automations: [], nowUnixMs: NOW, error: null }}
          waits={{ waits: WAITS, nowUnixMs: NOW, onCancel: noop }}
        />
      )}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {variant === "current" && (
          <>
        <div className="px-2">
          <HostsRosterSection
            hosts={hosts}
            candidates={[]}
            nowUnixMs={NOW}
            error={null}
            onAdd={noop}
            onRemove={noop}
            onStart={noop}
            onStop={noop}
            onExtend={noop}
            onCancelShutdown={noop}
            renderTaskOutput={() => null}
          />
        </div>
        <div className="flex items-start px-2 pt-2">
          <PendingWaitsIndicator waits={WAITS} nowUnixMs={NOW} onCancel={noop} />
        </div>
        <div className="px-2">
          <AutomationsSection automations={[]} nowUnixMs={NOW} error={null} />
        </div>
          </>
        )}
        <WorkQueueToolbar
          onNewTask={noop}
          land={{ waveCount: 3, onLand: noop, results: [] }}
          relations={{ shown: showRelations, onToggle: () => setShowRelations((shown) => !shown) }}
        />
        <WorkItemLinksContext.Provider value={prs ? PR_LINKS : null}>
        <LandPropagateContext.Provider value={LAND_PROPAGATE}>
          <WorkItemList
            branchResolutionByBranch={prs ? PR_RESOLUTIONS : undefined}
            nodes={prs ? NODES_WITH_OPEN_PRS : NODES}
            onStartSession={noop}
            startingNodeId={null}
            connectors={CONNECTORS}
            showConnectors={showRelations}
            renderSessionActivity={renderSessionActivity}
            onSetStatus={noop}
            onMove={noop}
          />
        </LandPropagateContext.Provider>
        </WorkItemLinksContext.Provider>
      </div>
    </div>
  );
}

// CSS-pixel viewports of the phones the Work Queue is tuned for, smallest first, plus the desktop
// sidebar the pane was designed in.
const MOBILE_VIEWPORTS = {
  galaxyS3: { name: "Samsung Galaxy S3 360×640", styles: { width: "360px", height: "640px" }, type: "mobile" },
  iphoneSe: { name: "iPhone SE 375×667", styles: { width: "375px", height: "667px" }, type: "mobile" },
  iphone14: { name: "iPhone 14 390×844", styles: { width: "390px", height: "844px" }, type: "mobile" },
  pixel2: { name: "Google Pixel 2 411×731", styles: { width: "411px", height: "731px" }, type: "mobile" },
  pixel7: { name: "Google Pixel 7 412×915", styles: { width: "412px", height: "915px" }, type: "mobile" },
  iphone14ProMax: { name: "iPhone 14 Pro Max 430×932", styles: { width: "430px", height: "932px" }, type: "mobile" },
  sidebar440: { name: "Desktop sidebar 440×1000", styles: { width: "440px", height: "1000px" }, type: "desktop" },
};

const meta: Meta<typeof WorkQueuePane> = {
  title: "WorkQueue/WorkQueuePane",
  component: WorkQueuePane,
  args: { variant: "current" },
  // The Work Queue is being optimised for phones: the pane fills the viewport, and the story opens
  // in a phone-sized one. The toolbar's viewport menu switches between these sizes.
  parameters: {
    layout: "fullscreen",
    viewport: { options: MOBILE_VIEWPORTS },
  },
  globals: { viewport: { value: "iphone14", isRotated: false } },
};
export default meta;

type Story = StoryObj<typeof WorkQueuePane>;

const onDevice = (value: keyof typeof MOBILE_VIEWPORTS, args: Partial<PaneProps> = {}): Story => ({
  args,
  globals: { viewport: { value, isRotated: false } },
});

const REVAMP = { variant: "revamp" as const, prs: true };

/** Revamp: Hosts, pending waits and Automations collapsed into one top bar; each opens on hover or tap. */
export const Revamp: Story = { args: REVAMP };
export const RevampOnGalaxyS3: Story = onDevice("galaxyS3", REVAMP);
export const RevampOnPixel7: Story = onDevice("pixel7", REVAMP);
/** A host starting (yellow indicator) and a VM powered down (stopped count). */
export const RevampWithAHostStarting: Story = { args: { ...REVAMP, hosts: HOSTS_WITH_A_START } };

/** The pane as it reads today (operator's screenshot, 2026-12-31), host names anonymised. */
export const Current: Story = {};
export const CurrentOnGalaxyS3: Story = onDevice("galaxyS3");
export const CurrentOnPixel2: Story = onDevice("pixel2");
export const CurrentOnPixel7: Story = onDevice("pixel7");
export const CurrentOnDesktopSidebar: Story = onDevice("sidebar440");
