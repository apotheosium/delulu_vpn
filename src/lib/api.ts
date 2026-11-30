import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Tunnel states reported by the daemon (`docs/ipc.md`). */
export type TunnelState =
  | "disconnected"
  | "connecting"
  | "connected"
  | "stopping"
  | "error";

export type MatchType =
  | "domain"
  | "suffix"
  | "keyword"
  | "regex"
  | "ip_cidr"
  | "port"
  | "process"
  | "rule_set";

export type Action = "proxy" | "direct" | "block";

/** Mirrors `ProfileDto` in `src-tauri/src/commands.rs`. Never contains the UUID. */
export interface Profile {
  id: string;
  name: string;
  host: string;
  port: number;
  sni: string;
  public_key: string;
  short_id: string;
  flow: string | null;
  fingerprint: string;
  created_at: number;
  updated_at: number;
}

/** Mirrors `StatusDto`. */
export interface Status {
  state: TunnelState | string;
  pid: number;
  since: number;
  last_error: string;
  profile: Profile | null;
}

/** Mirrors `RuleDto`. */
export interface Rule {
  id: string;
  profile_id: string | null;
  position: number;
  enabled: boolean;
  match_type: MatchType;
  match_value: string;
  action: Action;
  note: string | null;
  created_at: number;
  system: boolean;
}

/** Mirrors `SettingsDto`. */
export interface Settings {
  default_action: Action;
  dns_remote: string;
  dns_local: string | null;
  ipv6: boolean;
  tun_mtu: number;
  clash_port: number;
  clash_secret: string;
  log_level: string;
  dns_split: boolean;
  kill_switch: boolean;
}

export interface TunnelStateEvent {
  state: string;
  error: string;
}

export const status = (): Promise<Status> => invoke<Status>("status");

export const listProfiles = (): Promise<Profile[]> =>
  invoke<Profile[]>("list_profiles");

export const importProfile = (link: string): Promise<Profile> =>
  invoke<Profile>("import_profile", { link });

export const deleteProfile = (id: string): Promise<void> =>
  invoke<void>("delete_profile", { id });

export const connect = (
  profileId: string,
  killSwitch: boolean,
): Promise<Status> =>
  invoke<Status>("connect", { profileId, killSwitch });

export const disconnect = (): Promise<Status> => invoke<Status>("disconnect");

export const previewConfig = (profileId: string): Promise<string> =>
  invoke<string>("preview_config", { profileId });

export const listRules = (): Promise<Rule[]> => invoke<Rule[]>("list_rules");

export const saveRule = (rule: Rule): Promise<Rule> =>
  invoke<Rule>("save_rule", { rule });

export const deleteRule = (id: string): Promise<void> =>
  invoke<void>("delete_rule", { id });

export const reorderRules = (ids: string[]): Promise<void> =>
  invoke<void>("reorder_rules", { ids });

export const testRule = (
  domain: string,
  process: string | null,
): Promise<Rule | null> =>
  invoke<Rule | null>("test_rule", { domain, process });

export const getSettings = (): Promise<Settings> =>
  invoke<Settings>("get_settings");

export const saveSettings = (settings: Settings): Promise<Settings> =>
  invoke<Settings>("save_settings", { settings });

export const onTunnelState = (
  handler: (event: TunnelStateEvent) => void,
): Promise<UnlistenFn> =>
  listen<TunnelStateEvent>("tunnel-state", (event) => handler(event.payload));

export const onAppError = (
  handler: (message: string) => void,
): Promise<UnlistenFn> =>
  listen<string>("app-error", (event) => handler(event.payload));

/** Turn an unknown rejection from `invoke` into a readable line. */
export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unexpected error";
}
