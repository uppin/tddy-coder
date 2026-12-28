/**
 * Derives `pnpm-lock.yaml`, the lock Bazel reads, from `bun.lock`, and checks that the two agree.
 *
 *   bun scripts/web-lockfile.ts write    derive it again, after a change of `bun.lock`
 *   bun scripts/web-lockfile.ts check    fail when it is out of date, or when an npm package has an
 *                                        install script that scripts/web-install-scripts.json does not list
 */

/** An installed npm package, as far as its `package.json` tells. */
export type InstalledPackage = { name: string; scripts?: Record<string, string> };

/** One line for each package on whose version the two locks differ; empty when they agree. */
export function lockDisagreements(_bunLock: string, _pnpmLock: string): string[] {
  // TODO(npm-rules): implement
  throw new Error("lockDisagreements is not implemented");
}

/** `lock` without the download addresses, which name the registry of the host that derived it. */
export function withoutRegistryAddresses(_lock: string): string {
  // TODO(npm-rules): implement
  throw new Error("withoutRegistryAddresses is not implemented");
}

/** The installed packages npm would run a script for, less those `listed` with how they are covered. */
export function unlistedInstallScripts(_installed: InstalledPackage[], _listed: Record<string, string>): string[] {
  // TODO(npm-rules): implement
  throw new Error("unlistedInstallScripts is not implemented");
}
