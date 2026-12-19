/**
 * Lightweight OS detection and native shortcut formatting helpers
 * for macOS, Windows (WebView2), and Linux (WebKitGTK).
 */

export type HostPlatform = "mac" | "windows" | "linux";

let cachedPlatform: HostPlatform | null = null;

export function detectPlatform(): HostPlatform {
  if (cachedPlatform) return cachedPlatform;
  if (typeof navigator === "undefined") {
    return "linux";
  }

  const ua = (navigator.userAgent || "").toLowerCase();
  const plat = (navigator.platform || "").toLowerCase();

  if (plat.includes("mac") || ua.includes("macintosh") || ua.includes("mac os")) {
    cachedPlatform = "mac";
  } else if (plat.includes("win") || ua.includes("windows")) {
    cachedPlatform = "windows";
  } else {
    cachedPlatform = "linux";
  }
  return cachedPlatform;
}

export function isMacPlatform(): boolean {
  return detectPlatform() === "mac";
}

export function shortcutModLabel(): string {
  return isMacPlatform() ? "⌘" : "Ctrl+";
}

export function formatShortcut(key: string, shift = false): string {
  if (isMacPlatform()) {
    return shift ? `⌘⇧${key}` : `⌘${key}`;
  }
  return shift ? `Ctrl+Shift+${key}` : `Ctrl+${key}`;
}
