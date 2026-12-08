import { afterAll, beforeAll, expect, test } from "bun:test";
import { createHmac, randomInt } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { pairingInfo, readIdentity, type Identity } from "./identity";
import { startReceiver } from "./server";

const directory = mkdtempSync(join(tmpdir(), "talkis-watch-test-"));
const host = "127.0.0.1";
const utterances: Buffer[] = [];
const delivered: string[] = [];
let identity: Identity;
let port: number;
let receiver: { stop(): void };

const engine = createServer({ allowHalfOpen: true }, (socket) => {
  let headers = false;
  let body = Buffer.alloc(0);
  socket.on("error", () => {});
  socket.on("data", (bytes) => {
    body = Buffer.concat([body, typeof bytes === "string" ? Buffer.from(bytes) : bytes]);
    const boundary = body.indexOf("\r\n\r\n");
    if (headers || boundary < 0) return;
    expect(body.subarray(0, boundary).toString()).toContain("POST /v1/audio/transcriptions/live?");
    body = body.subarray(boundary + 4);
    headers = true;
    socket.write('HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{"status":"started"}\n');
  });
  socket.on("end", () => {
    utterances.push(body);
    socket.end('{"status":"final","text":"Проверка записи"}\n');
  });
});

beforeAll(async () => {
  identity = readIdentity(host, directory);
  await new Promise<void>((resolve) => engine.listen(0, host, resolve));
  const addr = engine.address();
  if (!addr || typeof addr === "string") throw new Error("Test engine failed to listen");
  for (let attempt = 0; attempt < 10; attempt++) {
    port = randomInt(20000, 45000);
    try {
      receiver = startReceiver({
        host, identity, basePort: port, model: "test", enginePort: addr.port,
        async destination() {
          return {
            async deliver(text: string): Promise<string> { delivered.push(text); return "pasted"; },
            cancel(): void {},
          };
        },
      });
      return;
    } catch (error) {
      if (attempt === 9) throw error;
    }
  }
});

afterAll(() => {
  receiver?.stop();
  engine.close();
  rmSync(directory, { recursive: true, force: true });
});

function dictate(interrupt = false): Promise<string> {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket("wss://" + host + ":" + (port + 1) + "/dictate", {
      headers: { Authorization: "Bearer " + identity.code }, tls: { ca: identity.certificate },
    });
    let result = "";
    ws.onerror = () => reject(new Error("WebSocket connection failed"));
    ws.onmessage = ({ data }) => {
      const event = JSON.parse(String(data));
      if (event.status === "ready") {
        ws.send(new Uint8Array([1, 2, 3, 4]));
        if (interrupt) ws.close();
        else ws.send("stop");
      }
      if (event.status === "error") reject(new Error(event.message));
      if (event.status === "final") result = event.text;
    };
    ws.onclose = () => resolve(result);
  });
}

test("bootstrap authenticates the certificate and omits the shared secret", async () => {
  const info = await (await fetch("http://" + host + ":" + port + "/pair")).json() as ReturnType<typeof pairingInfo>;
  expect(info.certificate).toBe(identity.certificate);
  expect(info.proof).toBe(createHmac("sha256", identity.code).update(info.certificate).digest("hex"));
  expect(JSON.stringify(info)).not.toContain(identity.code);
  expect(readIdentity(host, directory).code).toBe(identity.code);
});

test("an unpaired client cannot open a session", async () => {
  const response = await fetch("https://" + host + ":" + (port + 1) + "/dictate", {
    tls: { ca: identity.certificate }, headers: { Authorization: "Bearer incorrect" },
  });
  expect(response.status).toBe(401);
});

test("streams PCM, waits for stop, pastes once and accepts the next recording", async () => {
  expect(await dictate()).toBe("Проверка записи");
  expect(await dictate()).toBe("Проверка записи");
  expect(delivered.length).toBe(2);
  expect(utterances.at(-1)).toEqual(Buffer.from([1, 2, 3, 4]));
});

test("disconnect never pastes an interrupted recording", async () => {
  const previous = delivered.length;
  expect(await dictate(true)).toBe("");
  expect(await dictate()).toBe("Проверка записи");
  expect(delivered.length).toBe(previous + 1);
});
