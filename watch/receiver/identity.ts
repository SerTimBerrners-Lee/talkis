import { createHmac, randomInt, timingSafeEqual, X509Certificate } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { isIPv4 } from "node:net";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { mkdtempSync, rmSync } from "node:fs";

export interface Identity {
  certificate: string;
  privateKey: string;
  code: string;
}

export function isLocalAddress(host: string): boolean {
  if (!isIPv4(host)) return false;

  const [first, second] = host.split(".").map(Number);

  return first === 10 || first === 127 || (first === 192 && second === 168) ||
    (first === 172 && second >= 16 && second <= 31);
}

export function readIdentity(host: string, root: string): Identity {
  if (!isLocalAddress(host)) throw new Error("Укажите локальный IPv4-адрес компьютера.");
  mkdirSync(root, { recursive: true, mode: 0o700 });
  const path = join(root, "receiver-" + host + ".json");
  if (existsSync(path)) {
    const saved: Identity = JSON.parse(readFileSync(path, "utf8"));
    if (new Date(new X509Certificate(saved.certificate).validTo).getTime() > Date.now()) return saved;
  }

  const temp = mkdtempSync(join(tmpdir(), "talkis-watch-cert-"));
  try {
    const key = join(temp, "key.pem");
    const cert = join(temp, "cert.pem");
    const bundled = join(process.env.ProgramFiles || "C:/Program Files", "Git/usr/bin/openssl.exe");
    const openssl = existsSync(bundled) ? bundled : "openssl";
    execFileSync(openssl, ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256",
      "-days", "365", "-subj", "/CN=Talkis Watch", "-addext", "subjectAltName=IP:" + host,
      "-addext", "extendedKeyUsage=serverAuth", "-keyout", key, "-out", cert], { stdio: "pipe" });
    const code = Array.from({ length: 5 }, () => randomInt(10000).toString().padStart(4, "0")).join("");
    const identity: Identity = { certificate: readFileSync(cert, "utf8"), privateKey: readFileSync(key, "utf8"), code };
    const staging = path + "." + process.pid + ".tmp";
    writeFileSync(staging, JSON.stringify(identity), { mode: 0o600, flag: "wx" });
    renameSync(staging, path);

    return identity;
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

export function pairingInfo(identity: Identity): { certificate: string; proof: string } {
  const proof = createHmac("sha256", identity.code).update(identity.certificate, "utf8").digest("hex");

  return { certificate: identity.certificate, proof };
}

export function authorized(header: string | null, code: string): boolean {
  const actual = Buffer.from(header || "");
  const expected = Buffer.from("Bearer " + code);

  return actual.length === expected.length && timingSafeEqual(actual, expected);
}
