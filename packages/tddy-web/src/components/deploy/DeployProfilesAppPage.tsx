/**
 * The Deployment profiles page (`#remote-deploy` 3/8): the application shell around
 * `tddy-hosts-web`'s data container, as the Hosts page is.
 */

import { DeployProfilesContent } from "tddy-hosts-web";
import { AppShell } from "../shell/AppShell";

export function DeployProfilesAppPage({ onNavigate }: { onNavigate: (path: string) => void }) {
  return (
    <AppShell
      title="Deployment profiles"
      onNavigate={onNavigate}
      dataTestId="deploy-profiles-app-page"
    >
      <DeployProfilesContent />
    </AppShell>
  );
}
