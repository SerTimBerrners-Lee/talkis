import { describe, expect, test } from "bun:test";

import { TINY_ASR } from "../config/tinyAsr";
import { resolveDiarizationModel } from "./diarizationModels";

describe("timestamped recognition for local speaker separation", () => {
  const installed = { status: "downloaded" } as const;

  test("keeps the selected TinyASR pack even with Whisper installed", () => {
    const model = resolveDiarizationModel({
      whisperModel: TINY_ASR.model,
      localModels: { [TINY_ASR.id]: installed, "whisper-medium": installed },
    });

    expect(model?.model).toBe(TINY_ASR.model);
  });

  test("uses TinyASR as the only timed model after a completed installation", () => {
    const settings = {
      whisperModel: "ai-sage/GigaAM-v4",
      localModels: { [TINY_ASR.id]: installed },
    };

    expect(resolveDiarizationModel(settings)?.model).toBe(TINY_ASR.model);
    expect(
      resolveDiarizationModel({
        ...settings,
        localModels: { [TINY_ASR.id]: { status: "downloading" } },
      }),
    ).toBeNull();
  });

  test("preserves the preference for a stronger Whisper model", () => {
    expect(
      resolveDiarizationModel({
        whisperModel: "whisper-tiny",
        localModels: { "whisper-tiny": installed, "whisper-medium": installed },
      })?.model,
    ).toBe("whisper-medium");
  });
});
