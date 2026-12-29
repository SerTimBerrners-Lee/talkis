import { common, connection, hid } from '@kit.ConnectivityKit';
import { BusinessError } from '@kit.BasicServicesKit';

import { keyboardDescriptor, keyReports } from './Keyboard';

export class Peer {
  address: string;
  name: string;

  constructor(address: string, name: string) {
    this.address = address;
    this.name = name;
  }
}

function delay(): Promise<void> {
  return new Promise<void>((resolve): void => { setTimeout(resolve, 24); });
}

export class WatchKeyboard {
  private profile?: hid.HidDeviceProfile;
  private registered: boolean = false;
  private sending: boolean = false;
  private selected: string = '';
  private timer: number = -1;

  private update: (message: string, connected: boolean, peers: Peer[]) => void;

  constructor(update: (message: string, connected: boolean, peers: Peer[]) => void) {
    this.update = update;
  }

  start(): void {
    const device = hid.createHidDeviceProfile();
    this.profile = device;
    const description: hid.HidDeviceSdp = {
      name: 'Talkis', provider: 'Talkis', description: 'Watch keyboard',
      subclass: hid.Subclass.SUBCLASS_KEYBOARD, descriptors: keyboardDescriptor
    };
    device.registerHidDevice(description, {}, {}, (enabled: boolean): void => {
      if (this.profile !== device) return;
      this.registered = enabled;
      clearInterval(this.timer);
      if (!enabled) {
        this.close();
        this.update('Клавиатура отключена', false, []);
        return;
      }
      this.refresh();
      this.timer = setInterval((): void => this.refresh(), 1500);
    });
  }

  private refresh(): void {
    const device = this.profile;
    if (!device || !this.registered || this.sending) return;
    try {
      const hosts = device.getConnectedDevices();
      const ready = hosts.length === 1 && hosts[0] === this.selected;
      const peers: Peer[] = [];
      if (!ready) {
        const addresses = hosts.length > 0 ? hosts : connection.getPairedDevices();
        addresses.forEach((id: string): void => {
          peers.push(new Peer(id, connection.getRemoteDeviceName(id) || id.slice(-5)));
        });
      }
      this.update(ready ? 'Клавиатура подключена' : peers.length ? 'Выберите ПК' : 'Выполните сопряжение с ПК', ready, peers);
    } catch (e) {
      this.close();
      this.update('Bluetooth недоступен (' + (e as BusinessError).code + ')', false, []);
    }
  }

  connect(peer: Peer): void {
    const device = this.profile;
    if (!device || !this.registered || this.sending) return;
    this.selected = peer.address;
    try {
      if (!device.getConnectedDevices().includes(this.selected)) {
        device.connect({ address: this.selected, addressType: common.BluetoothAddressType.VIRTUAL });
      }
      this.refresh();
    } catch (e) {
      this.selected = '';
      this.update('Подключение не удалось (' + (e as BusinessError).code + ')', false, []);
    }
  }

  async type(text: string, russian: boolean): Promise<void> {
    const device = this.profile;
    if (!device || this.sending || !this.registered || !this.selected) throw new Error('Нет связи с ПК');
    const reports = keyReports(text, russian);
    this.sending = true;
    try {
      for (const report of reports) {
        if (this.profile !== device || !this.registered) throw new Error('Отправка отменена');
        const hosts = device.getConnectedDevices();
        if (hosts.length !== 1 || hosts[0] !== this.selected) throw new Error('Проверьте подключение ПК');
        device.sendReport(0, report);
        await delay();
        if (this.profile !== device) throw new Error('Отправка отменена');
        device.sendReport(0, new Uint8Array(8));
        await delay();
      }
    } finally {
      if (this.profile === device) this.releaseKeys(device);
      this.sending = false;
    }
  }

  private releaseKeys(device: hid.HidDeviceProfile): void {
    try { device.sendReport(0, new Uint8Array(8)); } catch {}
  }

  close(): void {
    clearInterval(this.timer);
    const device = this.profile;
    this.profile = undefined;
    this.selected = '';
    this.registered = false;
    if (!device) return;
    if (this.sending) this.releaseKeys(device);
    try { device.unregisterHidDevice(); } catch {}
  }
}
