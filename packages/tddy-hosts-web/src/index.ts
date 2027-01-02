/** tddy-hosts-web — hosts and VMs: the hosts screen and rows, desktop sign-in and operator prompt dialogs, host stats indicators, screen-sharing and VNC overlays. */
export { HostsScreen, type HostRow, type HostsScreenProps } from "./HostsScreen";
export { HostDesktopSignInDialog } from "./HostDesktopSignInDialog";
export { HostDesktopOverlay } from "./HostDesktopOverlay";
export { HostAddKeyAction } from "./HostAddKeyAction";
export { HostRowTelemetry } from "./HostRowTelemetry";
export { HostRowTooling } from "./HostRowTooling";
export { HostRowToolingCell } from "./HostRowToolingCell";
export { HostRowSshAgent } from "./HostRowSshAgent";
export { HostRowSshConfig } from "./HostRowSshConfig";
export { DerivedHostRows, type DerivedHostRowsProps } from "./DerivedHostRows";
export { HostRowRemoteDesktop } from "./HostRowRemoteDesktop";
export { HostStatsFooter, type HostStatsFooterProps } from "./HostStatsFooter";
export { CpuCoresIndicator } from "./CpuCoresIndicator";
export { DiskSpaceIndicator } from "./DiskSpaceIndicator";
export { MemoryIndicator } from "./MemoryIndicator";
export { LoadAverageIndicator } from "./LoadAverageIndicator";
export * from "./hostStatsFormat";
export { ScreenSharingOverlay } from "./ScreenSharingOverlay";
export { VncOverlay } from "./VncOverlay";
export { VmsScreen, type VmRow, type VmsScreenProps } from "./VmsScreen";
export { DefineVmPanel, type DefineVmPanelProps } from "./DefineVmPanel";
export { DemoVmControls } from "./DemoVmControls";
export { useHostTooling, type HostToolingReading } from "./useHostTooling";
export {
  useOperatorPrompts,
  useOperatorPromptAnswer,
  usePeerKeyConfirmation,
  type OperatorPromptView,
  type OperatorPromptAnswering,
  type OperatorPromptAnswerResult,
  type OperatorPromptConfirmResult,
} from "./operatorPrompts";
export { OperatorPromptDialog, type OperatorPromptDialogProps } from "./OperatorPromptDialog";
export { useHostStats, type HostDiskStats, type HostMemoryStats, type HostLoadStats, type UseHostStatsResult } from "./useHostStats";
export { screenSharingStartFailureText } from "./screenSharingStartFailure";
export { HostsContent } from "./HostsContent";
export { DeployProfilesContent, DEPLOY_PROFILES_TEST_ID } from "./DeployProfilesContent";
export {
  DeployProfileEditor,
  DEPLOY_PROFILE_EDITOR_TEST_ID,
  type DeployProfileEditorProps,
} from "./DeployProfileEditor";
