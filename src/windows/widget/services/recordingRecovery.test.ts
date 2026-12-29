import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";

import { MAX_RECORDING_DURATION_MS } from "../widgetConstants";
import { recoverWidgetRecording } from "./recordingRecovery";
import { createRecordingRuntimeController } from "./recordingRuntime";
import { restoredWidgetMachineState, widgetReducer } from "./widgetMachine";

describe("dictation after a widget reload", () => {
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");

  beforeAll(() => {
    Object.defineProperty(globalThis, "window", { configurable: true, value: { crypto } });
  });

  afterAll(() => {
    clearMocks();
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else Reflect.deleteProperty(globalThis, "window");
  });

  test("a cold start leaves the microphone closed", async () => {
    const commands: string[] = [];
    mockIPC((command) => {
      commands.push(command);
      return null;
    });

    expect(await recoverWidgetRecording()).toBeNull();
    expect(commands).toEqual(["active_widget_recording"]);
    expect(createRecordingRuntimeController().hasRecorder()).toBe(false);
  });

  test("reconnects the original live request without clearing its displayed text", async () => {
    const commands: string[] = [];
    mockIPC((command): unknown => {
      commands.push(command);
      if (command === "active_widget_recording") {
        return {
          elapsedMs: 1200,
          liveRequestId: "previous-live-request",
          settings: {
            useOwnKey: true, realtimeTranscriptionEnabled: true,
            whisperEndpoint: "http://127.0.0.1:8000", whisperModel: "ai-sage/GigaAM-v4-streaming",
          },
        };
      }
      if (command === "plugin:event|listen") return 1;
    }, { shouldMockEvents: true });

    const recovered = await recoverWidgetRecording();
    expect(recovered?.overlay?.requestId).toBe("previous-live-request");
    expect(commands).not.toContain("show_widget_text_overlay");
    recovered?.overlay?.dispose();
  });

  test("finishes the original native session and allows the next native start", async () => {
    const commands: string[] = [];
    const captureSettings = { useOwnKey: true, language: "ru", saveRecordingAudio: false };
    const liveTranscription = { requestId: "original", text: "Проверка" };

    mockIPC((command): unknown => {
      commands.push(command);
      if (command === "active_widget_recording") {
        return { elapsedMs: MAX_RECORDING_DURATION_MS + 60_000, liveRequestId: null, settings: captureSettings };
      }
      if (command === "stop_native_voice_recording") {
        return { audioBase64: "AAE=", mimeType: "audio/wav", peak: 0.25, rms: 0.1, liveTranscription };
      }
    });

    const before = Date.now();
    const recovered = await recoverWidgetRecording();
    if (!recovered) throw new Error("Expected the active native recording");
    expect(recovered.settings).toEqual(captureSettings);
    expect(recovered.startedAt).toBeGreaterThanOrEqual(before - MAX_RECORDING_DURATION_MS);
    expect(recovered.startedAt).toBeLessThanOrEqual(Date.now() - MAX_RECORDING_DURATION_MS);

    const machine = restoredWidgetMachineState(recovered.startedAt);
    for (const type of ["HOTKEY_RELEASED", "HOTKEY_PRESSED", "MANUAL_RECORDING_STOP"] as const) {
      expect(widgetReducer(machine, { type }).effects).toEqual([{ type: "stop_and_process" }]);
    }

    const runtime = createRecordingRuntimeController(true);
    expect(runtime.hasRecorder()).toBe(true);
    await runtime.stop();
    expect(runtime.hasAudioChunks()).toBe(true);
    expect(runtime.getLiveTranscription()).toEqual(liveTranscription);
    expect(commands).not.toContain("start_native_voice_recording");

    runtime.reset();
    await runtime.startNative({ widgetSettings: recovered.settings });
    expect(commands.filter((name) => name.includes("native_voice_recording"))).toEqual([
      "stop_native_voice_recording", "start_native_voice_recording",
    ]);
  });
});
