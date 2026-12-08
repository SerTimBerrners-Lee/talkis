import { abilityAccessCtrl, common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { window } from '@kit.ArkUI';

import { verifyReceiver, validHost } from '../Pairing';
import { Recording } from '../Recording';

@Entry
@Component
struct Index {
  @State host: string = '';
  @State code: string = '';
  @State state: string = 'setup';
  @State hint: string = '';
  private current?: Recording;
  private generation: number = 0;
  private ctx?: common.UIAbilityContext;
  private resumeOnOpen: boolean = false;
  private panel?: window.Window;

  aboutToAppear(): void {
    this.ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
    window.getLastWindow(this.ctx).then((panel: window.Window): void => { this.panel = panel; }).catch(() => {});
    this.restore().catch(() => { this.state = 'setup'; });
  }

  private async restore(): Promise<void> {
    if (!this.ctx) return;
    const id = this.generation;
    const prefs = await preferences.getPreferences(this.ctx, 'receiver');
    this.host = String(await prefs.get('host', ''));
    this.code = String(await prefs.get('code', ''));
    if (id !== this.generation || !this.host || !this.code) return;
    await this.begin();
  }

  private async begin(): Promise<void> {
    if (!this.ctx || this.current || this.state === 'connecting') return;
    const ctx = this.ctx;
    const id = ++this.generation;
    this.state = 'connecting';
    this.hint = 'Подключаюсь к ПК…';
    try {
      this.host = this.host.trim();
      this.code = this.code.replace(/\s/g, '');
      if (!validHost(this.host) || !/^\d{20}$/.test(this.code)) throw new Error('Введите адрес и 20 цифр кода.');
      const grant = await abilityAccessCtrl.createAtManager().requestPermissionsFromUser(ctx, ['ohos.permission.MICROPHONE']);
      if (grant.authResults[0] !== 0) throw new Error('Разрешите Talkis доступ к микрофону часов.');
      if (id !== this.generation) return;
      const cert = await verifyReceiver(ctx, this.host, this.code);
      if (id !== this.generation) return;
      const prefs = await preferences.getPreferences(ctx, 'receiver');
      await prefs.put('host', this.host);
      await prefs.put('code', this.code);
      await prefs.flush();
      if (id !== this.generation) return;
      const session = new Recording((state: string, info: string): void => {
        if (id !== this.generation) return;
        this.state = state;
        this.hint = info;
        this.panel?.setWindowKeepScreenOn(state === 'recording' || state === 'finishing').catch(() => {});
        if (state === 'idle') this.current = undefined;
      });
      this.current = session;
      await session.connect(this.host, this.code, cert);
    } catch (error) {
      if (id !== this.generation) return;
      this.current?.cancel('');
      this.current = undefined;
      this.state = 'setup';
      this.hint = (error as Error).message || 'Проверьте сеть и адрес ПК.';
    }
  }

  private leave(): void {
    this.generation++;
    this.panel?.setWindowKeepScreenOn(false).catch(() => {});
    this.current?.cancel('');
    this.current = undefined;
    if (this.state !== 'setup') this.state = 'idle';
    this.hint = '';
  }

  onPageHide(): void {
    this.resumeOnOpen = this.state !== 'setup' && validHost(this.host) && /^\d{20}$/.test(this.code);
    this.leave();
  }

  onPageShow(): void {
    if (this.resumeOnOpen) {
      this.resumeOnOpen = false;
      this.begin();
    }
  }

  aboutToDisappear(): void { this.leave(); }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('Talkis').fontSize(22).fontWeight(FontWeight.Bold).fontColor('#faf9f6')
        if (this.state === 'setup') {
          TextInput({ placeholder: 'IPv4 компьютера', text: this.host })
            .fontSize(15).onChange((v: string): void => { this.host = v; })
          TextInput({ placeholder: 'Код с ПК', text: this.code }).type(InputType.NUMBER_PASSWORD)
            .fontSize(15).onChange((v: string): void => { this.code = v; })
          Button('Подключить').onClick(() => { this.begin(); })
        } else if (this.state === 'recording') {
          Button('Закончить').onClick(() => {
            this.current?.stop().catch(() => this.current?.cancel('Не удалось завершить запись.'));
          })
        } else if (this.state === 'idle') {
          Button('Диктовать').onClick(() => { this.begin(); })
          Button('Сменить ПК').onClick(() => { this.state = 'setup'; this.hint = ''; })
        }
        if (this.hint) {
          Text(this.hint).fontColor('#faf9f6').fontSize(15).textAlign(TextAlign.Center).maxLines(4)
        }
      }.width('79%').padding({ top: 30, bottom: 28 })
    }.width('100%').height('100%').backgroundColor('#000000')
  }
}
