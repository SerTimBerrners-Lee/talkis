import type { TCPSocket } from "bun";

interface LiveCallbacks {
  ready(): void;
  partial(text: string): void;
  final(text: string): void;
  error(message: string): void;
}

export interface LiveStream {
  audio(frame: Uint8Array): void;
  finish(): void;
  cancel(): void;
}

// The installed Talkis runtime uses a duplex HTTP connection with raw PCM and
// a half-close at end of utterance. Its response is newline-delimited JSON.
export function openLiveStream(port: number, model: string, callbacks: LiveCallbacks): LiveStream {
  let socket: TCPSocket | undefined;
  const decoder = new TextDecoder();
  const queue: Uint8Array[] = [];
  let queued = 0;
  let finishing = false;
  let headers = false;
  let done = false;
  let pending = "";

  function fail(message: string): void {
    if (done) return;
    done = true;
    socket?.terminate();
    callbacks.error(message);
  }

  function flush(): void {
    if (!socket || done) return;
    while (queue.length > 0) {
      const first = queue[0];
      const sent = socket.write(first);
      if (sent < 0) return fail("Распознаватель закрыл соединение.");
      queued -= sent;
      if (sent < first.length) {
        queue[0] = first.subarray(sent);
        return;
      }
      queue.shift();
    }
    if (finishing) socket.shutdown();
  }

  function read(chunk: Uint8Array): void {
    if (done) return;
    pending += decoder.decode(chunk, { stream: true });
    if (pending.length > 256 * 1024) return fail("Слишком большой ответ распознавателя.");
    if (!headers) {
      const end = pending.indexOf("\r\n\r\n");
      if (end < 0) return;
      if (!/^HTTP\/1\.[01] 200\b/.test(pending.slice(0, end))) {
        return fail("Talkis отклонил поток. Проверьте выбранную локальную модель.");
      }
      headers = true;
      pending = pending.slice(end + 4);
    }

    let end: number;
    while (!done && (end = pending.indexOf("\n")) >= 0) {
      const line = pending.slice(0, end).trim();
      pending = pending.slice(end + 1);
      if (!line) continue;

      try {
        const event = JSON.parse(line);
        if (event.status === "started") callbacks.ready();
        if (event.status === "partial" && typeof event.text === "string") callbacks.partial(event.text);
        if (event.status === "error") return fail("Распознавание прервано.");
        if (event.status === "final" && typeof event.text === "string") {
          done = true;
          socket?.terminate();
          callbacks.final(event.text.trim());
        }
      } catch {
        return fail("Не удалось прочитать ответ распознавателя.");
      }
    }
  }

  void Bun.connect({
    hostname: "127.0.0.1", port,
    socket: {
      open(connection): void {
        if (done) { connection.terminate(); return; }
        socket = connection;
        const params = new URLSearchParams({ model, language: "ru" });
        const request = Buffer.from("POST /v1/audio/transcriptions/live?" + params + " HTTP/1.1\r\n" +
          "Host: 127.0.0.1:" + port + "\r\nContent-Type: application/octet-stream\r\n" +
          "X-Talkis-Audio-Format: pcm_s16le;rate=16000;channels=1\r\nConnection: close\r\n\r\n");
        queue.push(request);
        queued += request.length;
        flush();
      },
      data(_connection, chunk): void { read(chunk); },
      drain(): void { flush(); },
      error(): void { fail("Локальный распознаватель недоступен. Откройте Talkis."); },
      close(): void { fail("Распознаватель закрыл соединение до окончания диктовки."); },
    },
  }).catch(() => fail("Локальный распознаватель недоступен. Откройте Talkis."));

  return {
    audio(frame): void {
      if (done) return;
      queued += frame.length;
      if (queued > 256 * 1024) return fail("Распознаватель не успевает принимать звук.");
      queue.push(frame);
      flush();
    },
    finish(): void { finishing = true; flush(); },
    cancel(): void { done = true; socket?.terminate(); },
  };
}
