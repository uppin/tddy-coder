/**
 * Headless Electron/Chromium hangs at launch in sandboxed/container environments unless the OS
 * sandbox and GPU are disabled and /dev/shm is not used. `ELECTRON_EXTRA_LAUNCH_ARGS` does not apply
 * to Cypress's own browser: the flags go in through the `before:browser:launch` event.
 */
export function headlessLaunchOptions(
  browser: Cypress.Browser,
  launchOptions: Cypress.BeforeBrowserLaunchOptions,
): Cypress.BeforeBrowserLaunchOptions {
  if (browser.family === "chromium" || browser.name === "electron") {
    launchOptions.args.push("--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage");
  }
  return launchOptions;
}
