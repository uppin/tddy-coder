import { byTestId } from "../testIds";

/** Page object for the credential vault prompt. */
export const credentialVaultPromptPage = {
  passphrase: () => byTestId("credential-vault-passphrase"),
  submit: () => byTestId("credential-vault-submit"),
  error: () => byTestId("credential-vault-error"),
  /** Shown instead of the field on a page that is not on the daemon's machine. */
  thisMachineOnly: () => byTestId("credential-vault-this-machine-only"),

  /** Type `passphrase` and submit the prompt. */
  unlockWith: (passphrase: string) => {
    credentialVaultPromptPage.passphrase().type(passphrase);
    credentialVaultPromptPage.submit().click();
  },
};
