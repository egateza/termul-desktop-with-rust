/** macOS memakai tombol window native (traffic light) dan WebKit, yang tidak mengenal CSS `app-region`. */
export function detectMac(userAgent: string): boolean {
  return /\bMac OS X\b|\bMacintosh\b/.test(userAgent);
}

export const isMac = detectMac(navigator.userAgent);
