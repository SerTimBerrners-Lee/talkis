import { join } from "node:path";

import { readIdentity } from "./identity";
import { startReceiver } from "./server";
import { windowsTarget } from "./target";

const host = process.argv[2];
if (process.platform !== "win32" || !host || !process.env.LOCALAPPDATA) {
  throw new Error("Запуск на Windows: bun run watch:receiver <локальный IPv4 компьютера>");
}
const identity = readIdentity(host, join(process.env.LOCALAPPDATA, "TalkisWatch"));
const basePort = 18765;
const enginePort = Number(process.env.TALKIS_WATCH_STT_PORT || 8000);
const model = process.env.TALKIS_WATCH_MODEL || "ai-sage/GigaAM-v4-streaming";
const models = await fetch("http://127.0.0.1:" + enginePort + "/v1/models", { signal: AbortSignal.timeout(3000) });
const inventory = models.ok ? await models.json() as { data?: { id: string }[] } : {};
if (!Array.isArray(inventory.data) || !inventory.data.some((item) => item.id === model)) {
  throw new Error("Запустите Talkis с локальной потоковой моделью " + model);
}

startReceiver({ host, identity, model, enginePort, basePort, destination: windowsTarget });
console.info("Компьютер: " + host + "\nКод часов: " + identity.code.match(/.{4}/g)?.join(" ") +
  "\nЗавершите процесс, чтобы отключить приём.");
