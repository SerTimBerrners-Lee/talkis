import { TINY_ASR } from "../config/tinyAsr";
import type { AppSettings } from "./store";

interface TimedModel {
  id: string;
  model: string;
  label: string;
}

export const DIARIZATION_MODELS: readonly TimedModel[] = [
  {
    id: "whisper-large-v3-turbo",
    model: "whisper-large-v3-turbo",
    label: "Whisper Large V3 Turbo",
  },
  {
    id: "whisper-large-v3",
    model: "whisper-large-v3",
    label: "Whisper Large V3",
  },
  {
    id: "whisper-large-v2",
    model: "whisper-large-v2",
    label: "Whisper Large V2",
  },
  { id: "whisper-medium", model: "whisper-medium", label: "Whisper Medium" },
  { id: "whisper-small", model: "whisper-small", label: "Whisper Small" },
  { id: "whisper-base", model: "whisper-base", label: "Whisper Base" },
  { id: "whisper-tiny", model: "whisper-tiny", label: "Whisper Tiny" },
  { id: TINY_ASR.id, model: TINY_ASR.model, label: TINY_ASR.name },
];

const PREFERRED_WHISPER_IDS = new Set([
  "whisper-large-v3-turbo",
  "whisper-large-v3",
  "whisper-large-v2",
  "whisper-medium",
]);

// The setup dialog and the actual file request must agree on the timed model.
export function resolveDiarizationModel(
  settings: Pick<AppSettings, "whisperModel" | "localModels">,
): TimedModel | null {
  const selected = (settings.whisperModel || "").trim().toLowerCase();
  const installed = DIARIZATION_MODELS.filter(
    (option) => settings.localModels?.[option.id]?.status === "downloaded",
  );
  const current = installed.find(
    (option) => option.model.toLowerCase() === selected,
  );

  if (
    current &&
    (current.id === TINY_ASR.id || PREFERRED_WHISPER_IDS.has(current.id))
  ) {
    return current;
  }

  return (
    installed.find((option) => PREFERRED_WHISPER_IDS.has(option.id)) ??
    current ??
    installed[0] ??
    null
  );
}
