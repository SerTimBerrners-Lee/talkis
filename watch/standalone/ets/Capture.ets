import { audio } from '@kit.AudioKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const MAX_BYTES = 15 * 16000 * 2;

export class Capture {
  private mic?: audio.AudioCapturer;
  private ended: boolean = false;
  private pcm: Uint8Array = new Uint8Array(MAX_BYTES);
  private length: number = 0;
  private timer: number = -1;

  async start(done: () => void): Promise<void> {
    const mic = await audio.createAudioCapturer({
      streamInfo: {
        samplingRate: audio.AudioSamplingRate.SAMPLE_RATE_16000,
        channels: audio.AudioChannel.CHANNEL_1,
        sampleFormat: audio.AudioSampleFormat.SAMPLE_FORMAT_S16LE,
        encodingType: audio.AudioEncodingType.ENCODING_TYPE_RAW
      },
      capturerInfo: { source: audio.SourceType.SOURCE_TYPE_MIC, capturerFlags: 0 }
    });
    if (this.ended) { await mic.release(); return; }
    this.mic = mic;
    mic.on('readData', (frame: ArrayBuffer): void => {
      if (this.ended) return;
      const n = Math.min(frame.byteLength, MAX_BYTES - this.length);
      this.pcm.set(new Uint8Array(frame, 0, n), this.length);
      this.length += n;
    });
    await mic.start();
    if (!this.ended) this.timer = setTimeout(done, 15000);
  }

  async finish(): Promise<ArrayBuffer> {
    this.ended = true;
    clearTimeout(this.timer);
    const mic = this.mic;
    this.mic = undefined;
    if (mic) {
      try {
        mic.off('readData');
        if (mic.state === audio.AudioState.STATE_RUNNING) await mic.stop();
      } finally {
        await mic.release();
      }
    }
    hilog.info(0, 'TalkisWatch', 'PCM16 mono 16000, bytes=%{public}d', this.length);
    return this.pcm.buffer.slice(0, this.length);
  }
}
