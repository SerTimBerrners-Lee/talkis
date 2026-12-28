import { describe, expect, test } from "bun:test";

import { isBundledLocalLlmModelId, selectedLocalLlmModelId } from "../lib/localLlmSelection";
import { isVisibleLocalModel } from "./localCatalog";
import { LEGACY_NEMOTRON_MODELS, NEMOTRON_35_Q4, NEMOTRON_UNIFIED } from "./nemotron";

describe("local catalog rotation", () => {
  test("older models are available only when installed or selected", () => {
    const retired = [
      ...LEGACY_NEMOTRON_MODELS.map(({ model }) => model),
      "moonshine-streaming-small",
      "nvidia/parakeet-tdt-0.6b-v2",
      "nvidia/parakeet-tdt-0.6b-v3",
      "whisper-base",
      "whisper-medium",
      "qwen2.5-3b-instruct-q4",
      "qwen2.5-7b-instruct-q4",
      "qwen3-4b-instruct-q4",
      "qwen3-8b-instruct-q4",
      "phi-4-mini-instruct-q4",
      "nllb-200",
      "opus-mt-ru-en",
    ];

    for (const id of retired) {
      expect(isVisibleLocalModel(id, false, "other")).toBe(false);
      expect(isVisibleLocalModel(id, true)).toBe(true);
      expect(isVisibleLocalModel(id, false, id)).toBe(true);
    }
  });

  test("new and retained packages are available on first use", () => {
    for (const id of [
      NEMOTRON_UNIFIED.model,
      NEMOTRON_35_Q4.model,
      "moonshine-streaming-medium",
      "moonshine-streaming-tiny",
      "whisper-small",
      "hy-mt3-1.8b-q4",
      "opus-mt-ru-en-int8",
      "opus-mt-en-ru",
    ]) {
      expect(isVisibleLocalModel(id, false)).toBe(true);
    }
  });

  test("saved text model IDs resolve on the managed endpoint", () => {
    for (const id of [
      "qvikhr-3-1.7b-noreasoning-q4",
      "qwen3.5-0.8b-q4",
      "lfm2.5-2.6b-q4",
      "qwen3-4b-instruct-2507-q4",
      "qwen3.5-4b-q4",
      "qwen3-1.7b-instruct-q4",
      "gemma-3-4b-it-q4",
    ]) {
      expect(isVisibleLocalModel(id, false)).toBe(true);
      expect(isBundledLocalLlmModelId(id)).toBe(true);
      expect(selectedLocalLlmModelId({
        llmEndpoint: "http://127.0.0.1:8011/v1",
        llmModel: id,
      })).toBe(id);
    }
  });
});
