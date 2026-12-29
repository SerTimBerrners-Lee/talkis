import type { ServerWebSocket } from "bun";

import { authorized, isLocalAddress, pairingInfo, type Identity } from "./identity";
import { openLiveStream, type LiveStream } from "./live";

export interface Destination {
  deliver(text: string): Promise<string>;
  cancel(): void;
}

interface Session {
  state: "opening" | "recording" | "finishing" | "delivering";
  stream?: LiveStream;
  destination?: Destination;
  timer?: ReturnType<typeof setTimeout>;
  bytes: number;
  startedAt: number;
}

interface Options {
  host: string;
  basePort: number;
  identity: Identity;
  model: string;
  enginePort: number;
  destination(): Promise<Destination>;
}

export function startReceiver(options: Options): { stop(): void } {
  const { host, basePort, identity } = options;
  if (!isLocalAddress(host)) throw new Error("Требуется адрес домашней сети.");
  const proof = pairingInfo(identity);
  let active: ServerWebSocket<Session> | undefined;

  function release(ws: ServerWebSocket<Session>): void {
    clearTimeout(ws.data.timer);
    ws.data.stream?.cancel();
    ws.data.destination?.cancel();
    if (active === ws) active = undefined;
  }

  function fail(ws: ServerWebSocket<Session>, message: string): void {
    if (active !== ws) return;
    ws.send(JSON.stringify({ status: "error", message }));
    ws.close(1000);
    release(ws);
  }

  function deadline(ws: ServerWebSocket<Session>, ms: number): void {
    clearTimeout(ws.data.timer);
    ws.data.timer = setTimeout(() => fail(ws, "Время ожидания истекло."), ms);
  }

  const secure = Bun.serve<Session>({
    hostname: host, port: basePort + 1,
    tls: { key: identity.privateKey, cert: identity.certificate },
    fetch(req, server): Response | undefined {
      if (new URL(req.url).pathname !== "/dictate") return new Response(null, { status: 404 });
      if (!authorized(req.headers.get("Authorization"), identity.code)) return new Response(null, { status: 401 });
      if (active) return new Response("Диктовка уже идёт.", { status: 409 });
      if (server.upgrade(req, { data: { state: "opening", bytes: 0, startedAt: Date.now() } })) return;

      return new Response(null, { status: 400 });
    },
    websocket: {
      maxPayloadLength: 64 * 1024,
      idleTimeout: 45,
      async open(ws): Promise<void> {
        if (active) { ws.close(1013); return; }
        active = ws;
        deadline(ws, 20000);
        try {
          const destination = await options.destination();
          if (active !== ws) { destination.cancel(); return; }
          ws.data.destination = destination;
          ws.data.stream = openLiveStream(options.enginePort, options.model, {
            ready(): void {
              if (active !== ws || ws.data.state !== "opening") return;
              ws.data.state = "recording";
              deadline(ws, 300000);
              ws.send(JSON.stringify({ status: "ready" }));
            },
            partial(text): void {
              if (active === ws) ws.send(JSON.stringify({ status: "partial", text }));
            },
            async final(text): Promise<void> {
              if (active !== ws) return;
              if (ws.data.state !== "finishing") return fail(ws, "Диктовка неожиданно завершилась.");
              ws.data.state = "delivering";
              try {
                const delivery = text ? await destination.deliver(text) : "empty";
                if (active !== ws) return;
                ws.send(JSON.stringify({ status: "final", text, delivery }));
                console.info("watch dictation completed", { audioBytes: ws.data.bytes, elapsedMs: Date.now() - ws.data.startedAt, delivery });
                ws.close(1000);
                release(ws);
              } catch { fail(ws, "Не удалось передать распознанный текст в Windows."); }
            },
            error(message): void { fail(ws, message); },
          });
        } catch { fail(ws, "Не удалось подготовить приём диктовки."); }
      },
      message(ws, data): void {
        if (active !== ws) return;
        if (ws.data.state !== "recording") return fail(ws, "Звук пришёл вне записи.");
        if (typeof data === "string") {
          if (data !== "stop") return fail(ws, "Неизвестная команда часов.");
          ws.data.state = "finishing";
          deadline(ws, 30000);
          ws.data.stream?.finish();
          return;
        }
        ws.data.bytes += data.length;
        if (!data.length || data.length % 2 || ws.data.bytes > 16000 * 2 * 300) {
          return fail(ws, "Недопустимая длина записи.");
        }
        ws.data.stream?.audio(data);
      },
      close(ws): void { release(ws); },
    },
  });
  try {
    const bootstrap = Bun.serve({
      hostname: host, port: basePort,
      fetch(req): Response {
        if (req.method !== "GET" || new URL(req.url).pathname !== "/pair") return new Response(null, { status: 404 });

        return Response.json(proof, { headers: { "Cache-Control": "no-store" } });
      },
    });

    return { stop(): void { if (active) release(active); bootstrap.stop(true); secure.stop(true); } };
  } catch (error) {
    secure.stop(true);
    throw error;
  }
}
