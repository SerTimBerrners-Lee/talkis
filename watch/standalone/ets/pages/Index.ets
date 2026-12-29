import { abilityAccessCtrl, common, Permissions } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';
import { BusinessError, deviceInfo } from '@kit.BasicServicesKit';
import { hidebug, hilog } from '@kit.PerformanceAnalysisKit';

import asr from 'libwatchasr.so';
import { Capture } from '../Capture';
import { Peer, WatchKeyboard } from '../Bluetooth';

function memoryReading(): string {
  if (!canIUse('SystemCapability.HiviewDFX.HiProfiler.HiDebug')) return '';
  try {
    const kb = Number(hidebug.getPss());

    return kb > 0 ? ' · ' + Math.round(kb / 1024) + ' МБ' : '';
  } catch {
    return '';
  }
}

@Entry
@Component
struct Index {
  @State phase: string = 'idle';
  @State text: string = '';
  @State result: string = '';
  @State status: string = '';
  @State peers: Peer[] = [];
  @State ready: boolean = false;
  @State keyboardOn: boolean = false;
  private current?: Capture;
  private keyboard?: WatchKeyboard;
  private generation: number = 0;
  private panel?: window.Window;

  private async allow(permission: Permissions): Promise<boolean> {
    const ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
    const grant = await abilityAccessCtrl.createAtManager().requestPermissionsFromUser(ctx, [permission]);
    return grant.authResults[0] === 0;
  }

  private async begin(): Promise<void> {
    if (this.phase !== 'idle') return;
    const id = this.generation;
    this.phase = 'starting';
    this.result = '';
    try {
      const allowed = await this.allow('ohos.permission.MICROPHONE');
      if (id !== this.generation) return;
      if (!allowed) {
        this.result = 'Разрешите доступ к микрофону';
        this.phase = 'idle';
        return;
      }
      const ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
      const panel = await window.getLastWindow(ctx);
      if (id !== this.generation) return;
      this.panel = panel;
      await panel.setWindowKeepScreenOn(true).catch(() => {});
      if (id !== this.generation) { panel.setWindowKeepScreenOn(false).catch(() => {}); return; }
      this.text = '';
      const mic = new Capture();
      this.current = mic;
      await mic.start((): void => { if (this.current === mic) this.finish(); });
      if (this.current === mic) this.phase = 'recording';
    } catch (e) {
      if (id !== this.generation) return;
      this.release();
      this.result = 'Микрофон недоступен (' + (e as BusinessError).code + ')';
    }
  }

  private release(): void {
    this.current?.finish().catch(() => {});
    this.current = undefined;
    this.panel?.setWindowKeepScreenOn(false).catch(() => {});
    this.phase = 'idle';
  }

  private async finish(): Promise<void> {
    const mic = this.current;
    if (!mic || this.phase !== 'recording') return;
    this.current = undefined;
    this.phase = 'working';
    const id = this.generation;
    try {
      const audio = await mic.finish();
      if (id !== this.generation) return;
      if (audio.byteLength < 3200) {
        this.result = 'Слишком короткая запись';
        return;
      }
      const start = Date.now();
      const text = await asr.transcribe(audio);
      if (id !== this.generation) return;
      const ms = Date.now() - start;
      hilog.info(0, 'TalkisWatch', 'TinyASR duration_ms=%{public}d chars=%{public}d', ms, text.length);
      this.text = text;
      this.result = text ? (audio.byteLength / 32000).toFixed(1) + ' с · ' + ms + ' мс' + memoryReading() : 'Речь не обнаружена';
    } catch {
      if (id === this.generation) this.result = 'Не удалось распознать речь';
    } finally {
      if (id === this.generation) this.release();
    }
  }

  private disable(): void {
    this.keyboard?.close();
    this.keyboard = undefined;
    this.keyboardOn = false;
    this.ready = false;
    this.peers = [];
    this.status = '';
  }

  private async enable(): Promise<void> {
    if (this.phase !== 'idle' || this.keyboardOn) return;
    if (deviceInfo.sdkApiVersion < 23 || !canIUse('SystemCapability.Communication.Bluetooth.Core')) {
      this.status = 'Режим клавиатуры недоступен';
      return;
    }
    const id = this.generation;
    this.phase = 'connecting';
    try {
      const allowed = await this.allow('ohos.permission.ACCESS_BLUETOOTH');
      if (id !== this.generation) return;
      if (!allowed) { this.status = 'Разрешите Bluetooth'; return; }
      this.keyboardOn = true;
      this.status = 'Включаю клавиатуру…';
      const keyboard = new WatchKeyboard((message: string, connected: boolean, peers: Peer[]): void => {
        if (id !== this.generation || this.keyboard !== keyboard) return;
        this.status = message;
        this.ready = connected;
        this.peers = peers;
      });
      this.keyboard = keyboard;
      keyboard.start();
    } catch (e) {
      if (id !== this.generation) return;
      this.disable();
      const code = (e as BusinessError).code;
      this.status = code === 801 || !code ? 'Режим клавиатуры недоступен' : 'Bluetooth недоступен (' + code + ')';
    } finally {
      if (id === this.generation) this.phase = 'idle';
    }
  }

  private async send(value: string): Promise<void> {
    if (!this.ready || !this.keyboard || this.phase !== 'idle') return;
    this.phase = 'sending';
    const id = this.generation;
    try {
      await this.keyboard.type(value, true);
      if (id === this.generation) this.result = 'Отправлено';
    } catch (e) {
      if (id === this.generation) this.result = (e as Error).message || 'Передача прервана';
    } finally {
      if (id === this.generation) this.phase = 'idle';
    }
  }

  onPageHide(): void {
    this.generation++;
    this.disable();
    this.release();
  }

  aboutToDisappear(): void { this.onPageHide(); }

  build() {
    Scroll() {
      Column({ space: 7 }) {
        Text('Talkis').fontSize(22).fontWeight(FontWeight.Bold).fontColor('#faf9f6')
        if (this.phase === 'recording') {
          Text('Говорите').fontColor('#faf9f6')
          Button('Закончить').onClick(() => { this.finish(); })
        } else if (this.phase === 'idle') {
          Button('Диктовать').onClick(() => { this.begin(); })
        } else {
          Text(this.phase === 'working' ? 'Распознаю…' : this.phase === 'sending' ? 'Отправляю…' : 'Подключаюсь…')
            .fontColor('#faf9f6')
        }
        if (this.text) {
          Text(this.text).fontSize(17).fontColor('#faf9f6').textAlign(TextAlign.Center)
        }
        if (this.result) {
          Text(this.result).fontSize(14).fontColor('#bcb6ad').textAlign(TextAlign.Center)
        }
        if (this.phase === 'idle') {
          if (this.status) {
            Text(this.status).fontSize(15).fontColor('#faf9f6').textAlign(TextAlign.Center)
          }
          if (this.ready) {
            Button('Тест 12345').onClick(() => { this.send('12345'); })
            if (this.text) {
              Button('Отправить · RU').onClick(() => { this.send(this.text); })
            }
          }
          ForEach(this.peers, (peer: Peer) => {
            Button(peer.name).onClick(() => { this.keyboard?.connect(peer); })
          }, (peer: Peer): string => peer.address)
          if (this.keyboardOn) {
            Button('Отключить').onClick(() => { this.disable(); })
          } else {
            Button('Bluetooth').onClick(() => { this.enable(); })
          }
        }
      }.width('76%').padding({ top: 32, bottom: 34 })
    }.width('100%').height('100%').backgroundColor('#000000')
  }
}
