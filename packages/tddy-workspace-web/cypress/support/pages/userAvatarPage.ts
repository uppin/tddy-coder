import { byTestId } from "../testIds";

/** Page object for the top-bar profile icon and its "sign in again" warning. */
export const userAvatarPage = {
  trigger: () => byTestId("user-profile-trigger"),
  attentionBadge: () => byTestId("user-profile-attention"),
  signInAgainTooltip: () => byTestId("github-signin-again-tooltip"),
  signInAgainAction: () => byTestId("github-signin-again-action"),
  dismissTooltip: () => byTestId("github-signin-again-dismiss"),
  menuProblem: () => byTestId("profile-menu-github-problem"),

  /** Open the profile menu. */
  openMenu: () => userAvatarPage.trigger().click(),
};
