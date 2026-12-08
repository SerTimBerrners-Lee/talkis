import { buffer } from '@kit.ArkTS';
import { common } from '@kit.AbilityKit';
import { cryptoFramework } from '@kit.CryptoArchitectureKit';
import { fileIo } from '@kit.CoreFileKit';
import { http } from '@kit.NetworkKit';

interface Bootstrap {
  certificate: string;
  proof: string;
}

// Both the numeric pairing code and PEM certificates contain ASCII only.
function asciiBytes(text: string): Uint8Array {
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);

  return bytes;
}

export function validHost(host: string): boolean {
  if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(host)) return false;
  const parts = host.split('.').map((part: string): number => Number(part));
  if (parts.some((part: number): boolean => part > 255)) return false;

  return parts[0] === 10 || (parts[0] === 192 && parts[1] === 168) ||
    (parts[0] === 172 && parts[1] >= 16 && parts[1] <= 31);
}

export async function verifyReceiver(ctx: common.UIAbilityContext, host: string, code: string): Promise<string> {
  if (!validHost(host) || !/^\d{20}$/.test(code)) throw new Error('Проверьте адрес ПК и 20 цифр кода.');
  const req = http.createHttp();
  try {
    const response = await req.request('http://' + host + ':18765/pair', {
      method: http.RequestMethod.GET, expectDataType: http.HttpDataType.STRING,
      connectTimeout: 4500, readTimeout: 4500, maxLimit: 8192, usingCache: false
    });
    if (response.responseCode !== 200) throw new Error('Приёмник недоступен.');
    const record = JSON.parse(response.result as string) as Bootstrap;
    const key = await cryptoFramework.createSymKeyGenerator('HMAC').convertKey({
      data: asciiBytes(code)
    });
    const mac = cryptoFramework.createMac('SHA256');
    await mac.init(key);
    await mac.update({ data: asciiBytes(record.certificate) });
    const digest = await mac.doFinal();
    const expected = buffer.from(digest.data).toString('hex');
    if (expected !== record.proof) throw new Error('Код не соответствует этому компьютеру.');

    const path = ctx.filesDir + '/receiver-ca.pem';
    const handle = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
    try { fileIo.writeSync(handle.fd, record.certificate); } finally { fileIo.closeSync(handle); }

    return path;
  } finally {
    req.destroy();
  }
}
