/**
 * The end-to-end specs that need the built Storybook and nothing else, as the Bazel test
 * `//packages/tddy-web:storybook-specs` runs them. It starts no program: the driver of the test
 * serves the Storybook and passes its address as `baseUrl`. `cypress.config.ts` runs the same specs
 * by hand (`bun run cypress:e2e`).
 */
import { defineConfig } from "cypress";
import { headlessLaunchOptions } from "./cypress/support/headlessBrowser";

export default defineConfig({
  e2e: {
    specPattern: "cypress/e2e/**/*.cy.{ts,tsx}",
    supportFile: "cypress/support/e2e.ts",
    setupNodeEvents(on) {
      on("before:browser:launch", headlessLaunchOptions);
    },
  },
});
