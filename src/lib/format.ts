/**
 * Formatting and lightweight client-side validation helpers.
 */

export function formatBytes(bytes: number, decimals = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const k = 1024;
  const idx = Math.min(
    Math.floor(Math.log(bytes) / Math.log(k)),
    units.length - 1
  );
  const value = bytes / Math.pow(k, idx);
  const unit = units[idx] ?? "B";
  const digits = idx === 0 ? 0 : value >= 100 ? 0 : decimals;
  return `${value.toFixed(digits)} ${unit}`;
}

export function formatCompactBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0M";
  const gib = bytes / (1024 * 1024 * 1024);
  if (gib >= 1) {
    return `${gib.toFixed(gib >= 10 ? 0 : 1)}G`;
  }
  const mib = bytes / (1024 * 1024);
  return `${Math.round(mib)}M`;
}

export function formatRelativeTime(iso: string, nowMs = Date.now()): string {
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return "Unknown";
  const diffSec = Math.max(0, Math.round((nowMs - parsed) / 1000));
  if (diffSec < 5) return "Just now";
  if (diffSec < 60) return `${diffSec}s ago`;
  const diffMin = Math.round(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.round(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  const diffDay = Math.round(diffHr / 24);
  if (diffDay === 1) return "Yesterday";
  if (diffDay < 30) return `${diffDay}d ago`;
  return new Date(parsed).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

export function formatEndpoint(
  host: string | null | undefined,
  port: number | null | undefined,
  fallbackSerial?: string
): string {
  if (host && port) {
    return host.includes(":") ? `[${host}]:${port}` : `${host}:${port}`;
  }
  if (host) return host;
  return fallbackSerial ?? "Unknown";
}

export function formatDeviceLabel(
  model: string | null | undefined,
  fallback: string
): string {
  const cleaned = model?.trim().replace(/_/g, " ");
  return cleaned && cleaned.length > 0 ? cleaned : fallback;
}

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below
  }
  try {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}

export function isValidHost(raw: string): boolean {
  const host = raw.trim();
  if (!host || host.length > 253 || host.startsWith("-")) return false;
  if (/[\s'"`\\/;]/.test(host)) return false;

  // IPv4 check
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(host)) {
    const octets = host.split(".").map(Number);
    return octets.every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
  }

  // Basic IPv6 literal check
  if (host.includes(":")) {
    return /^[0-9a-fA-F:]+$/.test(host);
  }

  // RFC-1123 hostname
  return /^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$/.test(
    host
  );
}

export function parsePort(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d{1,5}$/.test(trimmed)) return null;
  const num = Number(trimmed);
  if (!Number.isInteger(num) || num < 1 || num > 65535) return null;
  return num;
}

export { isMacPlatform, shortcutModLabel, detectPlatform, formatShortcut } from "./platform.ts";
