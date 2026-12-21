import { invoke } from "@tauri-apps/api/core";

import { isWindowsPlatform } from "./platform";
import type { EffectiveTheme } from "./theme";

export async function syncWindowsTitlebarTheme(
  theme: EffectiveTheme,
): Promise<void> {
  if (!isWindowsPlatform()) return;

  await invoke("set_settings_titlebar_theme", { theme });
}
