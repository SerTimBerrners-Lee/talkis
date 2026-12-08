import { invoke } from "@tauri-apps/api/core";

import { logError, logInfo } from "../../../lib/logger";
import type { AppSettings } from "../../../lib/store";
import { formatErrorMessage } from "../../../lib/utils";
import { MAX_RECORDING_DURATION_MS } from "../widgetConstants";
import { widgetDocument } from "./recordingRuntime";
import {
  startDictationStreamOverlaySession,
  type DictationStreamOverlaySession,
} from "./transcriptionPipeline";

interface ActiveWidgetRecording {
  elapsedMs: number;
  liveRequestId: string | null;
  settings: AppSettings;
}

export interface RecoveredWidgetRecording {
  startedAt: number;
  settings: AppSettings;
  overlay: DictationStreamOverlaySession | null;
}

export async function recoverWidgetRecording(): Promise<RecoveredWidgetRecording | null> {
  const active = await invoke<ActiveWidgetRecording | null>("active_widget_recording", { widgetDocument });
  if (!active) return null;

  const startedAt = Date.now() - Math.min(active.elapsedMs, MAX_RECORDING_DURATION_MS);
  void logInfo("RECORDING", `Restoring active native dictation after widget reload: elapsed_ms=${active.elapsedMs}`);

  const overlay = active.liveRequestId
    ? await startDictationStreamOverlaySession(active.settings, active.liveRequestId).catch((error) => {
        void logError("DICTATION_STREAM", `Could not reconnect live overlay: ${formatErrorMessage(error)}`);
        return null;
      })
    : null;

  return { startedAt, settings: active.settings, overlay };
}
