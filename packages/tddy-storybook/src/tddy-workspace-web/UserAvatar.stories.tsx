import type { Meta, StoryObj } from "@storybook/react";
import type { ReactElement } from "react";
import { create } from "@bufbuild/protobuf";
import { AuthPortProvider } from "tddy-client-web";
import { GitHubUserSchema } from "tddy-client-web/gen/auth_pb";
import { anAuthDouble } from "tddy-client-web/testkit";
import { UserAvatar } from "tddy-workspace-web";

// The profile icon in the top bar. `SignInAgain` is the state after GitHub answered 401 to the
// operator's token: "!" on the icon and a closeable tooltip.
// Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md

const operator = create(GitHubUserSchema, {
  id: 7n,
  login: "uppin",
  avatarUrl: "https://avatars.githubusercontent.com/u/7?v=4",
  name: "Operator",
});

function withProblem(githubCredentialProblem: string) {
  return (Story: () => ReactElement) => (
    <AuthPortProvider port={anAuthDouble({ user: operator, githubCredentialProblem })}>
      <div style={{ display: "flex", justifyContent: "flex-end", padding: 16, minHeight: 200 }}>
        <Story />
      </div>
    </AuthPortProvider>
  );
}

const meta: Meta<typeof UserAvatar> = {
  title: "components/signin/UserAvatar",
  component: UserAvatar,
  args: { user: operator, onLogout: () => {} },
};

export default meta;

type Story = StoryObj<typeof UserAvatar>;

export const SignedIn: Story = { decorators: [withProblem("")] };

export const SignInAgain: Story = {
  decorators: [
    withProblem(
      "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials",
    ),
  ],
};
