import { LEGACY_NEMOTRON_MODELS } from "./nemotron";

// Use canonical speech IDs, text model IDs and translation provider IDs.
// Keep the native entries so existing installations can still be managed.
const RETIRED_MODELS = new Set([
  ...LEGACY_NEMOTRON_MODELS.map(({ model }) => model),
  "whisper-base",
  "whisper-medium",
  "nvidia/parakeet-tdt-0.6b-v2",
  "nvidia/parakeet-tdt-0.6b-v3",
  "moonshine-streaming-small",
  "qwen2.5-3b-instruct-q4",
  "qwen2.5-7b-instruct-q4",
  "qwen3-4b-instruct-q4",
  "qwen3-8b-instruct-q4",
  "phi-4-mini-instruct-q4",
  "opus-mt-ru-en",
  "nllb-200",
]);

export function isVisibleLocalModel(
  id: string,
  installed: boolean,
  selectedId?: string,
): boolean {
  return installed || id === selectedId || !RETIRED_MODELS.has(id);
}
