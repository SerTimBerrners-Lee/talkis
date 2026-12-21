export function isWindowsPlatform(): boolean {
  if (typeof navigator === "undefined") return false;

  return /^(Win32|Win64|Windows)/i.test(navigator.platform) ||
    /Windows NT/i.test(navigator.userAgent);
}
