import { audio } from '@kit.AudioKit';
import { webSocket } from '@kit.NetworkKit';

interface ReceiverEvent {
  status: string;
  text?: string;
  delivery?: string;
  message?: string;
}

export class Recording {
  private socket: webSocket.WebSocket = webSocket.createWebSocket();
  private mic?: audio.AudioCapturer;
  private ended: boolean = false;
  private stopping: boolean = false;
  private queued: number = 0;
  private writes: Promise<void> = Promise.resolve();
  private timer: number = -1;
  private update: (state: string, info: string) => void;

  constructor(update: (state: string, info: string) => void) {
    this.update = update;
  }

  private timeout(ms: number): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.cancel('Нет ответа от ПК.'), ms);
  }

  async connect(host: string, code: string, cert: string): Promise<void> {
    this.timeout(20000);
    this.socket.on('message', (err, value) => {
      if (this.ended) return;
      if (err || typeof value !== 'string') { this.cancel('Ошибка соединения.'); return; }
      try {
        const event = JSON.parse(value) as ReceiverEvent;
        if (event.status === 'ready') {
          this.startMic().catch(() => this.cancel('Микрофон недоступен.'));
        } else if (event.status === 'partial' && !this.stopping) {
          this.update('recording', event.text || 'Говорите');
        } else if (event.status === 'final') {
          const result = event.delivery === 'clipboard' ? 'Текст в буфере ПК' : (event.text || 'Речь не обнаружена');
          this.cancel(result);
        } else if (event.status === 'error') {
          this.cancel(event.message || 'Ошибка распознавания.');
        }
      } catch { this.cancel('Не удалось прочитать ответ ПК.'); }
    });
    this.socket.on('error', () => this.cancel('Нет соединения с ПК.'));
    this.socket.on('close', () => this.cancel('Соединение завершено.'));
    const headers: Record<string, string> = { 'Authorization': 'Bearer ' + code };
    await this.socket.connect('wss://' + host + ':18766/dictate', { caPath: cert, header: headers });
  }

  private async startMic(): Promise<void> {
    const mic = await audio.createAudioCapturer({
      streamInfo: {
        samplingRate: audio.AudioSamplingRate.SAMPLE_RATE_16000, channels: audio.AudioChannel.CHANNEL_1,
        sampleFormat: audio.AudioSampleFormat.SAMPLE_FORMAT_S16LE, encodingType: audio.AudioEncodingType.ENCODING_TYPE_RAW
      },
      capturerInfo: { source: audio.SourceType.SOURCE_TYPE_MIC, capturerFlags: 0 }
    });
    if (this.ended) { await mic.release(); return; }
    this.mic = mic;
    mic.on('readData', (frame: ArrayBuffer): void => {
      if (this.ended) return;
      if (this.queued + frame.byteLength > 128000) { this.cancel('Связь с ПК слишком медленная.'); return; }
      const bytes = frame.slice(0);
      this.queued += bytes.byteLength;
      this.writes = this.writes.then(async (): Promise<void> => {
        if (!this.ended && !(await this.socket.send(bytes))) throw new Error('send');
      }).catch(() => this.cancel('Передача звука прервана.')).finally(() => { this.queued -= bytes.byteLength; });
    });
    await mic.start();
    if (this.ended) return;

    this.timeout(300000);
    this.update('recording', 'Говорите');
  }

  async stop(): Promise<void> {
    if (this.stopping || this.ended || !this.mic) return;
    this.stopping = true;
    this.update('finishing', 'Распознаю…');
    this.timeout(30000);
    const mic = this.mic;
    await mic.stop();
    mic.off('readData');
    await this.writes;
    if (this.ended) return;
    await mic.release();
    this.mic = undefined;
    if (!this.ended && !(await this.socket.send('stop'))) this.cancel('Не удалось завершить запись.');
  }

  cancel(message: string): void {
    if (this.ended) return;
    this.ended = true;
    clearTimeout(this.timer);
    this.socket.close().catch(() => {});
    const mic = this.mic;
    this.mic = undefined;
    if (mic) {
      mic.off('readData');
      mic.release().catch(() => {});
    }
    this.update('idle', message);
  }
}
