import { describe, expect, it } from "bun:test";

import {
  buildOnboardingLocalSttPatch,
  formatOnboardingDownloadProgress,
  matchesOnboardingTestPhrase,
  normalizeOnboardingTestPhrase,
  resolveOnboardingModelId,
} from "./onboarding";
import {
  ONBOARDING_STT_MODELS,
  SETUP_STT_CHOICES,
  setupSttChoices,
} from "../config/onboardingSttModels";
import { GIGAAM_V4, resolveInstalledLocalSttModel } from "../config/gigaamV4";
import {
  LEGACY_NEMOTRON_MODELS,
  NEMOTRON_35_Q4,
  NEMOTRON_UNIFIED,
} from "../config/nemotron";
import { localModelModeSettingsPatch } from "./modelMode";
import { TINY_ASR } from "../config/tinyAsr";

describe("onboarding local STT helpers", () => {
  it("normalizes casing, spacing and е/ё without removing punctuation", () => {
    expect(
      normalizeOnboardingTestPhrase(
        "  СЕГОДНЯ   ХОРОШАЯ ПОГОДА , и я говорю ясно.  ",
      ),
    ).toBe("сегодня хорошая погода, и я говорю ясно.");
  });

  it("requires the recognized words and punctuation to match", () => {
    const expected = "Сегодня хорошая погода, и я говорю ясно.";

    expect(
      matchesOnboardingTestPhrase(
        "сегодня хорошая погода, и я говорю ясно.",
        expected,
      ),
    ).toBe(true);
    expect(
      matchesOnboardingTestPhrase(
        "Сегодня хорошая погода и я говорю ясно.",
        expected,
      ),
    ).toBe(false);
    expect(
      matchesOnboardingTestPhrase(
        "Сегодня плохая погода, и я говорю ясно.",
        expected,
      ),
    ).toBe(false);
  });

  it("keeps the active bundled model when onboarding is reopened", () => {
    expect(
      resolveOnboardingModelId([], {
        whisperEndpoint: "http://127.0.0.1:18220",
        whisperModel: "Qwen/Qwen3-ASR-0.6B",
      }),
    ).toBe("qwen3-asr-06b");
  });

  it("prefers an already installed onboarding model", () => {
    expect(
      resolveOnboardingModelId(["whisper-small"], {
        whisperEndpoint: "https://api.openai.com",
        whisperModel: "gpt-4o-transcribe",
      }),
    ).toBe("whisper-small");
  });

  it("offers one GigaAM v4 download and keeps an existing offline package usable", () => {
    const variants = ONBOARDING_STT_MODELS.filter((model) =>
      model.model.startsWith(GIGAAM_V4.legacyModel),
    );
    expect(variants.map((model) => model.model)).toEqual([GIGAAM_V4.model]);
    expect(
      resolveOnboardingModelId([GIGAAM_V4.legacyModel], {
        whisperEndpoint: "http://127.0.0.1:8000",
        whisperModel: GIGAAM_V4.legacyModel,
      }),
    ).toBe(GIGAAM_V4.id);
    expect(
      resolveInstalledLocalSttModel(
        GIGAAM_V4.model,
        new Set([GIGAAM_V4.legacyModel]),
      ),
    ).toBe(GIGAAM_V4.legacyModel);
    expect(
      resolveInstalledLocalSttModel(
        GIGAAM_V4.model,
        new Set([GIGAAM_V4.legacyModel, GIGAAM_V4.model]),
      ),
    ).toBe(GIGAAM_V4.model);
  });

  it("selects the installed TinyASR package and keeps it when reopening setup", () => {
    const model = SETUP_STT_CHOICES.find((entry) => entry.id === TINY_ASR.id)!;
    const patch = buildOnboardingLocalSttPatch({
      settings: { localModels: {} },
      model,
    });

    expect(patch.whisperModel).toBe(TINY_ASR.model);
    expect(patch.localModels?.[TINY_ASR.id]?.status).toBe("downloaded");
    expect(
      resolveOnboardingModelId(["whisper-small", TINY_ASR.model], {
        whisperEndpoint: "http://127.0.0.1:8000",
        whisperModel: TINY_ASR.model,
      }),
    ).toBe(TINY_ASR.id);
  });

  it("recommends Unified Q4 for a fresh setup and for local mode", () => {
    expect(
      resolveOnboardingModelId([], {
        whisperEndpoint: "",
        whisperModel: "",
      }),
    ).toBe(NEMOTRON_UNIFIED.id);
    expect(localModelModeSettingsPatch().whisperModel).toBe(NEMOTRON_UNIFIED.model);
    expect(setupSttChoices([]).map((entry) => entry.id)).toEqual([
      NEMOTRON_UNIFIED.id,
      NEMOTRON_35_Q4.id,
      TINY_ASR.id,
    ]);
    expect(SETUP_STT_CHOICES.filter((model) => model.recommended).map((model) => model.id))
      .toEqual([NEMOTRON_UNIFIED.id]);
  });

  it("keeps installed Nemotron models selectable without conflating Q4 and Q8", () => {
    for (const legacy of LEGACY_NEMOTRON_MODELS) {
      const installed = [legacy.model, NEMOTRON_35_Q4.model];
      const choices = setupSttChoices(installed);

      expect(choices.filter((model) => installed.includes(model.model))).toHaveLength(2);
      expect(resolveOnboardingModelId(installed, {
        whisperEndpoint: "http://127.0.0.1:8000",
        whisperModel: legacy.model,
      })).toBe(legacy.id);
    }
  });

  it("activates local STT without removing unrelated settings", () => {
    const model = ONBOARDING_STT_MODELS[0];
    const patch = buildOnboardingLocalSttPatch({
      settings: {
        localModels: {
          existing: { status: "downloaded" },
        },
      },
      model,
      endpoint: "http://127.0.0.1:18220",
    });

    expect(patch).toMatchObject({
      useOwnKey: true,
      provider: "custom",
      whisperApiKey: "",
      whisperEndpoint: "http://127.0.0.1:18220",
      whisperModel: model.model,
    });
    expect(patch.localModels?.existing).toEqual({ status: "downloaded" });
    expect(patch.localModels?.[model.id]?.status).toBe("downloaded");
  });

  it("formats determinate download progress", () => {
    expect(formatOnboardingDownloadProgress(50_000_000, 200_000_000)).toBe(
      "50 / 200 MB",
    );
    expect(formatOnboardingDownloadProgress(0, null)).toBe("");
  });
});
