/**
 * Between the daemon's settings and the form that edits them.
 *
 * Two rules live here, and both are hazards if they leak into the component. The daemon never
 * returns its API secret, so the form holds only whether one is stored, and an update that leaves
 * the secret field blank must omit the field rather than send an empty string — which would clear
 * the daemon's credentials. And an update carries the *complete* settings message, so every field
 * the form holds goes back, not only the edited one.
 */

import { create } from "@bufbuild/protobuf";
import {
  DaemonSettingsSchema,
  IceGathering,
  type DaemonSettings,
  type GetConfigResponse,
} from "tddy-client-web/gen/daemon_config_pb";

/** The ICE gathering policy as the select control holds it. */
export type LivekitIceGathering = "gather_once" | "gather_continually";

export interface DaemonSettingsFormState {
  livekitUrl: string;
  livekitPublicUrl: string;
  livekitApiKey: string;
  /** What the operator typed. Blank means "leave the stored secret alone". */
  livekitApiSecret: string;
  livekitCommonRoom: string;
  /** True when the daemon holds a secret. Display only — never the secret itself. */
  livekitApiSecretSet: boolean;
  /**
   * Whether the daemon joins its common room. The operator's switch: off preserves every other
   * field, so turning LiveKit back on is one toggle rather than four credentials retyped.
   */
  livekitEnabled: boolean;
  /**
   * How the daemon's ICE agent gathers host candidates. `gather_once` is the default — the
   * SDK's continual re-gathering leaks the superseded ICE sockets on every network change
   * (livekit/rust-sdks#1512).
   */
  livekitIceGathering: LivekitIceGathering;
  /**
   * The app debug tools' stored master switch (`#app-debug`). Edited like LiveKit's: off keeps
   * the URL list, so switching back on needs no retyping.
   */
  debugToolsEnabled: boolean;
  /** The git URLs a project matches to be a tddy-coder project, as the daemon holds them. */
  debugToolsProjectUrls: string[];
  /** Display only: the names of the projects this daemon hosts that match the URL list. */
  debugToolsEligibleProjects: string[];
  webPort: string;
  webHost: string;
}

/** The form as the daemon's current configuration describes it. */
export function toFormState(response: GetConfigResponse): DaemonSettingsFormState {
  // A daemon with no `livekit:` block has no LiveKit settings at all, which reads as blank fields
  // rather than as an empty server address.
  const livekit = response.settings?.livekit;
  const listen = response.settings?.listen;
  return {
    livekitUrl: livekit?.url ?? "",
    livekitPublicUrl: livekit?.publicUrl ?? "",
    livekitApiKey: livekit?.apiKey ?? "",
    // The daemon reports that a secret exists, never the secret — so there is nothing to fill in.
    livekitApiSecret: "",
    livekitCommonRoom: livekit?.commonRoom ?? "",
    livekitApiSecretSet: livekit?.apiSecretSet ?? false,
    // A daemon with no `livekit:` block joins no common room, so the toggle reads off rather than
    // defaulting to on for a room that does not exist.
    livekitEnabled: livekit?.enabled ?? false,
    // Unspecified — a configuration that predates the key — reads as the default the daemon
    // applies, so the control never shows a value the daemon is not running.
    livekitIceGathering:
      livekit?.iceGathering === IceGathering.GATHER_CONTINUALLY
        ? "gather_continually"
        : "gather_once",
    webPort: listen?.webPort === undefined ? "" : String(listen.webPort),
    webHost: listen?.webHost ?? "",
    // A daemon with no `app_debug_tools:` block runs with the tools off and an empty list, which
    // is the message's own default — an update sends it back the same way.
    debugToolsEnabled: response.settings?.appDebugTools?.enabled ?? false,
    debugToolsProjectUrls: response.settings?.appDebugTools?.projectUrls ?? [],
    // The section renders only while the daemon hosts a project the URL list matches; this is the
    // read-only status that says which ones.
    debugToolsEligibleProjects:
      response.appDebugTools?.eligibleProjects.map((project) => project.name) ?? [],
  };
}

/** The complete settings message an update carries back. */
export function toUpdateSettings(form: DaemonSettingsFormState): DaemonSettings {
  return create(DaemonSettingsSchema, {
    livekit: {
      url: form.livekitUrl,
      publicUrl: form.livekitPublicUrl,
      apiKey: form.livekitApiKey,
      // A blank field means "leave the stored secret alone". Sending it as an empty string would
      // clear the daemon's credentials, so the field is left out of the message entirely.
      apiSecret: form.livekitApiSecret === "" ? undefined : form.livekitApiSecret,
      commonRoom: form.livekitCommonRoom,
      // The operator's switch, always sent: the daemon assigns what the update carries, so a flag
      // left out of the message would read as "switch it off" rather than "leave it alone".
      enabled: form.livekitEnabled,
      // The policy, always sent explicitly: unspecified would read as the daemon's default, and
      // only the explicit value proves the operator's choice reached the wire.
      iceGathering:
        form.livekitIceGathering === "gather_continually"
          ? IceGathering.GATHER_CONTINUALLY
          : IceGathering.GATHER_ONCE,
      // `api_secret_set` is read-only: the daemon ignores it on update.
    },
    listen: {
      webPort: form.webPort === "" ? undefined : Number(form.webPort),
      webHost: form.webHost,
    },
    // Always sent, list included: the daemon assigns what the update carries, so the list survives
    // the tools being switched off and switching back on needs no retyping.
    appDebugTools: {
      enabled: form.debugToolsEnabled,
      projectUrls: form.debugToolsProjectUrls,
    },
  });
}
