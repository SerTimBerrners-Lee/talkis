// USB keyboard usages. Windows interprets the keys using its active layout.
const RU_KEYS = "фисвуапршолдьтщзйкыегмцчня";
const EN_KEYS = "abcdefghijklmnopqrstuvwxyz";
const SHIFT = 2;

function keyFor(char: string, russian: boolean): number {
  const letter = char.toLowerCase();
  const index = (russian ? RU_KEYS : EN_KEYS).indexOf(letter);

  if (index >= 0) return 4 + index;
  if ("1234567890".includes(char)) return 30 + "1234567890".indexOf(char);
  if (char === " ") return 44;
  if (char === "-") return 45;
  if (char === "!") return 30;

  if (russian) {
    const special = "хъжэёбю";
    const codes = [47, 48, 51, 52, 53, 54, 55];
    const position = special.indexOf(letter);
    if (position >= 0) return codes[position];
    if (char === "." || char === ",") return 56;
    if (char === "?") return 36;
    if (char === ":") return 35;
  } else {
    if (char === ".") return 55;
    if (char === ",") return 54;
    if (char === "?") return 56;
    if (char === ":") return 51;
  }

  throw new Error("Проверьте раскладку и символы");
}

export function keyReports(text: string, russian: boolean): Uint8Array[] {
  if (text.length === 0 || text.length > 256) throw new Error("Нужно от 1 до 256 символов");

  const reports: Uint8Array[] = [];
  for (let i = 0; i < text.length; i++) {
    const ch = text.charAt(i);
    const shifted = ch !== ch.toLowerCase() || "!:?".includes(ch) || (russian && ch === ",");
    reports.push(new Uint8Array([shifted ? SHIFT : 0, 0, keyFor(ch, russian), 0, 0, 0, 0, 0]));
  }

  return reports;
}

export const keyboardDescriptor = new Uint8Array([
  0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x05, 0x07,
  0x19, 0xe0, 0x29, 0xe7, 0x15, 0, 0x25, 1, 0x75, 1, 0x95, 8, 0x81, 2,
  0x95, 1, 0x75, 8, 0x81, 1,
  0x95, 6, 0x75, 8, 0x15, 0, 0x25, 0x65, 0x19, 0, 0x29, 0x65, 0x81, 0,
  0xc0
]);
