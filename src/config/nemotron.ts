export const NEMOTRON_UNIFIED = {
  id: "nemotron-labs-unified-asr-06b-q4",
  model: "nvidia/nemotron-labs-unified-asr-0.6b-q4",
  name: "NVIDIA Nemotron Labs Unified ASR 0.6B Q4",
  descriptionKey: "models.local.nemotron-unified-q4.description",
  initials: "NU",
  downloadBytes: 485_229_440,
  sizeLabel: "485 MB",
  languageLabel: "25",
  engineLabel: "Nemotron",
  supportsStreaming: true,
  recommended: true,
} as const;

export const NEMOTRON_35_Q4 = {
  id: "nemotron-35-asr-streaming-06b-q4",
  model: "nvidia/nemotron-3.5-asr-streaming-0.6b-q4",
  name: "NVIDIA Nemotron 3.5 ASR Streaming 0.6B Q4",
  descriptionKey: "models.local.nemotron-35-q4.description",
  initials: "N3",
  downloadBytes: 495_831_520,
  sizeLabel: "496 MB",
  // NVIDIA lists 32 ready locales, including regional variants of four languages.
  languageLabel: "28",
  engineLabel: "Nemotron",
  supportsStreaming: true,
} as const;

// These identifiers must keep resolving to the original files, including on upgrade.
export const NEMOTRON_35_Q8 = {
  id: "nemotron-35-asr-streaming-06b",
  model: "nvidia/nemotron-3.5-asr-streaming-0.6b",
  name: "NVIDIA Nemotron 3.5 ASR Streaming 0.6B Q8",
  descriptionKey: "models.local.nemotron-35-asr-streaming-06b.description",
  initials: "N3",
  downloadBytes: 751_094_240,
  sizeLabel: "751 MB",
  languageLabel: NEMOTRON_35_Q4.languageLabel,
  engineLabel: "Nemotron",
  supportsStreaming: true,
} as const;

export const NEMOTRON_EN = {
  id: "nemotron-speech-streaming-en-06b",
  model: "nvidia/nemotron-speech-streaming-en-0.6b",
  name: "NVIDIA Nemotron Speech Streaming EN 0.6B",
  descriptionKey: "models.local.nemotron-speech-streaming-en-06b.description",
  initials: "NS",
  downloadBytes: 730_000_000,
  sizeLabel: "730 MB",
  languageLabel: "English",
  engineLabel: "Nemotron",
  supportsStreaming: true,
} as const;

export const LEGACY_NEMOTRON_MODELS = [NEMOTRON_35_Q8, NEMOTRON_EN] as const;

export const NEMOTRON_MODELS = [
  NEMOTRON_UNIFIED,
  NEMOTRON_35_Q4,
  ...LEGACY_NEMOTRON_MODELS,
] as const;

export function isLegacyNemotron(model: string): boolean {
  return LEGACY_NEMOTRON_MODELS.some((entry) => entry.model === model);
}
