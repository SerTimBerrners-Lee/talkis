import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import type { Destination } from "./server";

export async function windowsTarget(): Promise<Destination> {
  const script = fileURLToPath(new URL("./target.ps1", import.meta.url));
  const child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-STA", "-File", script], {
    stdio: ["pipe", "pipe", "ignore"], windowsHide: true,
  });
  const output = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  // Keep startup errors observable while also avoiding an unhandled EPIPE if
  // the target helper exits between the readiness notification and delivery.
  child.stdin.on("error", () => {});
  const failure = new Promise<never>((_, reject) => child.on("error", reject));
  try {
    const hello = await Promise.race([output.next(), failure]);
    if (hello.value !== "ready") throw new Error("Не удалось запомнить активное окно Windows.");
  } catch (error) {
    child.kill();
    throw error;
  }

  return {
    async deliver(text): Promise<string> {
      const line = text.replace(/[\x00-\x1f\x7f]+/g, " ").trim();
      if (!line) return "empty";
      child.stdin.end(Buffer.from(line, "utf8").toString("base64") + "\n");
      const reply = await Promise.race([output.next(), failure]);
      if (reply.value !== "pasted" && reply.value !== "clipboard") throw new Error("Windows не приняла текст.");

      return reply.value;
    },
    cancel(): void { child.kill(); },
  };
}
