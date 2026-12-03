import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react";
import { WorkItemGroupRow } from "tddy-workqueue-web";
import type { GroupRollupViewModel, GroupSection, WorkItem } from "tddy-workqueue-web";

/**
 * A work item group (`#pr-groups` 2/5): one row over gh stacks and free PRs, collapsed with its
 * roll-up, expanded into its members — each stack bottom first, then the free PRs. The member rows
 * here are placeholders; in the queue view each is a full `WorkItemRow`.
 */

function item(itemId: string, title: string, overrides: Partial<WorkItem> = {}): WorkItem {
  return {
    itemId,
    title,
    description: "",
    branchSuggestion: null,
    branch: null,
    sessionId: null,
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

const member = (itemId: string, number: number) =>
  item(itemId, `PR #${number}`, { branch: `feat/automations-${number}`, memberOf: "g1" });

const N1 = member("n1", 1096);
const N2 = member("n2", 1097);
const N3 = member("n3", 1098);
const N4 = member("n4", 1099);
const N5 = member("n5", 1110);

const GROUP = item("g1", "#automations — idle events + automations engine", {
  labels: ["automations"],
  group: { stacks: [{ number: 1100, members: ["n1", "n2", "n3"] }], free: ["n4"] },
});

const ONE_STACK: GroupSection[] = [{ kind: "stack", number: 1100, members: [N1, N2, N3] }];
const TWO_STACKS_AND_FREE: GroupSection[] = [
  { kind: "stack", number: 1100, members: [N1, N2, N3] },
  { kind: "stack", number: null, members: [N5] },
  { kind: "free", members: [N4] },
];

function rollup(overrides: Partial<GroupRollupViewModel> = {}): GroupRollupViewModel {
  return {
    phase: "open",
    memberCount: 4,
    merged: 1,
    open: 3,
    planned: 0,
    closed: 0,
    checks: { running: 1, failed: 0, succeeded: 18 },
    attention: [],
    ...overrides,
  };
}

function MemberPlaceholder({ member }: { member: WorkItem }) {
  return (
    <div style={{ border: "1px solid var(--border, #ddd)", borderRadius: 6, padding: "6px 10px", fontSize: 13 }}>
      {member.title} · {member.branch}
    </div>
  );
}

function Interactive({
  sections,
  rollup: value,
  startExpanded = false,
}: {
  sections: GroupSection[];
  rollup?: GroupRollupViewModel;
  startExpanded?: boolean;
}) {
  const [expanded, setExpanded] = useState(startExpanded);
  return (
    <WorkItemGroupRow
      group={GROUP}
      rollup={value}
      sections={sections}
      expanded={expanded}
      onToggleExpanded={() => setExpanded((open) => !open)}
      renderMember={(m) => <MemberPlaceholder member={m} />}
    />
  );
}

const meta: Meta<typeof WorkItemGroupRow> = {
  title: "WorkQueue/WorkItemGroupRow",
  component: WorkItemGroupRow,
  decorators: [
    (Story) => (
      <div style={{ width: 460 }}>
        <Story />
      </div>
    ),
  ],
};
export default meta;

type Story = StoryObj<typeof WorkItemGroupRow>;

export const Collapsed: Story = { render: () => <Interactive sections={ONE_STACK} rollup={rollup()} /> };

export const ExpandedOneStack: Story = {
  render: () => <Interactive sections={ONE_STACK} rollup={rollup()} startExpanded />,
};

export const TwoStacksAndFreePrs: Story = {
  render: () => <Interactive sections={TWO_STACKS_AND_FREE} rollup={rollup({ memberCount: 5, open: 4 })} startExpanded />,
};

export const MixedWithAttention: Story = {
  render: () => (
    <Interactive
      sections={TWO_STACKS_AND_FREE}
      rollup={rollup({
        memberCount: 5,
        open: 4,
        attention: [
          { itemId: "n2", reason: "conflicts" },
          { itemId: "n3", reason: "needs-repoint" },
          { itemId: "n4", reason: "checks-failed" },
        ],
      })}
    />
  ),
};

export const AllMerged: Story = {
  render: () => (
    <Interactive
      sections={ONE_STACK}
      rollup={rollup({ phase: "merged", memberCount: 3, merged: 3, open: 0, checks: { running: 0, failed: 0, succeeded: 27 } })}
    />
  ),
};

export const Empty: Story = {
  render: () => (
    <Interactive
      sections={[]}
      rollup={rollup({ phase: "empty", memberCount: 0, merged: 0, open: 0, checks: { running: 0, failed: 0, succeeded: 0 } })}
    />
  ),
};

export const FailingChecks: Story = {
  render: () => (
    <Interactive
      sections={ONE_STACK}
      rollup={rollup({ checks: { running: 2, failed: 3, succeeded: 11 }, attention: [{ itemId: "n2", reason: "checks-failed" }] })}
    />
  ),
};

export const RollupNotYetRead: Story = { render: () => <Interactive sections={ONE_STACK} /> };

// `#pr-groups` 5/5 — the group session control.
export const WithStartGroupSession: Story = {
  render: () => (
    <WorkItemGroupRow
      group={GROUP}
      rollup={rollup()}
      sections={ONE_STACK}
      expanded={false}
      onToggleExpanded={() => undefined}
      renderMember={(m) => <MemberPlaceholder member={m} />}
      onStartGroupSession={() => undefined}
      startGroupBlocker={null}
    />
  ),
};

export const StartGroupSessionBlocked: Story = {
  render: () => (
    <WorkItemGroupRow
      group={GROUP}
      rollup={rollup()}
      sections={ONE_STACK}
      expanded={false}
      onToggleExpanded={() => undefined}
      renderMember={(m) => <MemberPlaceholder member={m} />}
      onStartGroupSession={() => undefined}
      startGroupBlocker="group session sess-group is running"
    />
  ),
};

export const WithLiveGroupSession: Story = {
  render: () => (
    <WorkItemGroupRow
      group={{ ...GROUP, sessionId: "sess-group" }}
      rollup={rollup()}
      sections={ONE_STACK}
      expanded={false}
      onToggleExpanded={() => undefined}
      renderMember={(m) => <MemberPlaceholder member={m} />}
      groupSession={{ sessionId: "sess-group" }}
      onOpenSession={() => undefined}
    />
  ),
};
