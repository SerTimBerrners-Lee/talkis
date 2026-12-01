import { invoke } from "@tauri-apps/api/core";

export function readPreference<T>(key: string, reload = false): Promise<T | null> {
  return invoke<T | null>("read_preference", { key, reload });
}

export function savePreferences(changes: Record<string, unknown>): Promise<void> {
  return invoke("save_preferences", { changes });
}
