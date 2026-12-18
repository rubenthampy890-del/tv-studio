/**
 * Typed Tauri v2 IPC wrapper for TV Studio (Milestone 1).
 * Safely guards against running outside the Tauri desktop shell (e.g. vite preview).
 */
import { invoke, type Channel } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  IPC_EVENTS,
  type ActiveConnection,
  type AdbBinaryInfo,
  type AdbDeviceEntry,
  type AdbWarningPayload,
  type AnimationScales,
  type ApkInstallResult,
  type ApkPreflightInfo,
  type AppHubCatalog,
  type AppHubReleaseInfo,
  type ConnectRequest,
  type ConnectResult,
  type DebloatBackupMeta,
  type DebloatCatalog,
  type DebloatProgressEvent,
  type DeepLinkResult,
  type DeviceTelemetry,
  type DiagnosticExportResult,
  type DisconnectResult,
  type DiscoveredDevice,
  type DiscoveryResult,
  type ErrorCode,
  type InstallProgressEvent,
  type InstalledPackage,
  type IpcError,
  type KeyCodeInput,
  type LauncherApp,
  type MdnsDiscoveryResult,
  type PackageBatchResult,
  type PairRequest,
  type PairResult,
  type PreviewStateEvent,
  type RestoreLauncherResult,
  type SaveDeviceRequest,
  type SavedDevice,
  type ScreenshotResult,
  type SetLauncherResult,
  type StartPreviewArgs,
  type StartPreviewResult,
  type TrimCachesResult,
  type WallpaperMode,
  type WallpaperResult,
} from "../types/ipc.ts";

const KNOWN_ERROR_CODES = new Set<ErrorCode>([
  "ADB_NOT_FOUND",
  "ADB_TIMEOUT",
  "ADB_COMMAND_FAILED",
  "INVALID_INPUT",
  "PAIRING_FAILED",
  "CONNECTION_FAILED",
  "DEVICE_UNAUTHORIZED",
  "DEVICE_OFFLINE",
  "NO_ACTIVE_DEVICE",
  "DISCOVERY_FAILED",
  "TELEMETRY_FAILED",
  "STORAGE_ERROR",
  "NOT_IMPLEMENTED",
  "UNKNOWN",
]);

export function isTauriEnvironment(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    window.__TAURI_INTERNALS__ !== undefined
  );
}

export function isIpcError(err: unknown): err is IpcError {
  if (typeof err !== "object" || err === null) return false;
  const candidate = err as Record<string, unknown>;
  return (
    typeof candidate.code === "string" &&
    KNOWN_ERROR_CODES.has(candidate.code as ErrorCode) &&
    typeof candidate.message === "string" &&
    typeof candidate.recoverable === "boolean"
  );
}

export function normalizeIpcError(err: unknown): IpcError {
  if (isIpcError(err)) {
    return {
      code: err.code,
      message: err.message,
      detail: typeof err.detail === "string" ? err.detail : null,
      recoverable: err.recoverable,
    };
  }
  if (err instanceof Error) {
    return {
      code: "UNKNOWN",
      message: err.message || "An unexpected error occurred.",
      detail: null,
      recoverable: true,
    };
  }
  if (typeof err === "string" && err.trim().length > 0) {
    return {
      code: "UNKNOWN",
      message: err,
      detail: null,
      recoverable: true,
    };
  }
  return {
    code: "UNKNOWN",
    message: "An unexpected desktop error occurred.",
    detail: null,
    recoverable: true,
  };
}

function desktopBridgeError(): IpcError {
  return {
    code: "ADB_NOT_FOUND",
    message: "Open TV Studio as a desktop app to connect to devices over Wi-Fi.",
    detail: "Tauri IPC bridge is unavailable in a standalone browser preview.",
    recoverable: false,
  };
}

async function safeInvoke<T>(
  command: string,
  args?: Record<string, unknown>
): Promise<T> {
  if (!isTauriEnvironment()) {
    throw desktopBridgeError();
  }
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

/* 4.1 ADB Runtime */

export function getAdbStatus(): Promise<AdbBinaryInfo> {
  return safeInvoke<AdbBinaryInfo>("get_adb_status");
}

/* 4.2 Discovery */

export function scanNetwork(
  subnetOverride?: string | null,
  timeoutMs?: number | null
): Promise<DiscoveryResult> {
  return safeInvoke<DiscoveryResult>("scan_network", {
    subnetOverride: subnetOverride ?? null,
    timeoutMs: timeoutMs ?? null,
  });
}

export function discoverMdns(
  timeoutMs?: number | null
): Promise<MdnsDiscoveryResult> {
  return safeInvoke<MdnsDiscoveryResult>("discover_mdns", {
    timeoutMs: timeoutMs ?? null,
  });
}

export function discoverAll(
  timeoutMs?: number | null
): Promise<DiscoveryResult> {
  return safeInvoke<DiscoveryResult>("discover_all", {
    timeoutMs: timeoutMs ?? null,
  });
}

/* 4.3 Pairing & Connection */

export function pairDevice(request: PairRequest): Promise<PairResult> {
  return safeInvoke<PairResult>("pair_device", { request });
}

export function connectDevice(request: ConnectRequest): Promise<ConnectResult> {
  return safeInvoke<ConnectResult>("connect_device", { request });
}

export function disconnectDevice(
  serial?: string | null
): Promise<DisconnectResult> {
  return safeInvoke<DisconnectResult>("disconnect_device", {
    serial: serial ?? null,
  });
}

export function listAdbDevices(): Promise<AdbDeviceEntry[]> {
  return safeInvoke<AdbDeviceEntry[]>("list_adb_devices");
}

export function getActiveDevice(): Promise<ActiveConnection | null> {
  return safeInvoke<ActiveConnection | null>("get_active_device");
}

export function setActiveDevice(serial: string): Promise<ActiveConnection> {
  return safeInvoke<ActiveConnection>("set_active_device", { serial });
}

/* 4.4 Telemetry */

export function getDeviceTelemetry(
  serial?: string | null
): Promise<DeviceTelemetry> {
  return safeInvoke<DeviceTelemetry>("get_device_telemetry", {
    serial: serial ?? null,
  });
}

/* 4.5 Saved Devices */

export function listSavedDevices(): Promise<SavedDevice[]> {
  return safeInvoke<SavedDevice[]>("list_saved_devices");
}

export function saveDevice(request: SaveDeviceRequest): Promise<SavedDevice> {
  return safeInvoke<SavedDevice>("save_device", { request });
}

export function updateDeviceNickname(
  id: string,
  nickname: string
): Promise<SavedDevice> {
  return safeInvoke<SavedDevice>("update_device_nickname", { id, nickname });
}

export function removeSavedDevice(id: string): Promise<boolean> {
  return safeInvoke<boolean>("remove_saved_device", { id });
}

export function reconnectSavedDevice(id: string): Promise<ConnectResult> {
  return safeInvoke<ConnectResult>("reconnect_saved_device", { id });
}

/* 5. Events */

async function safeListen<T>(
  eventName: string,
  handler: (payload: T) => void
): Promise<UnlistenFn> {
  if (!isTauriEnvironment()) {
    return () => {};
  }
  try {
    return await listen<T>(eventName, (event) => {
      handler(event.payload);
    });
  } catch {
    return () => {};
  }
}

export function onConnectionChanged(
  handler: (connection: ActiveConnection | null) => void
): Promise<UnlistenFn> {
  return safeListen<ActiveConnection | null>(
    IPC_EVENTS.CONNECTION_CHANGED,
    handler
  );
}

export function onDiscoveryDeviceFound(
  handler: (device: DiscoveredDevice) => void
): Promise<UnlistenFn> {
  return safeListen<DiscoveredDevice>(
    IPC_EVENTS.DISCOVERY_DEVICE_FOUND,
    handler
  );
}

export function onAdbWarning(
  handler: (warning: AdbWarningPayload) => void
): Promise<UnlistenFn> {
  return safeListen<AdbWarningPayload>(IPC_EVENTS.ADB_WARNING, handler);
}

/* 6.1 Milestone 2 — Live Screen Preview & Remote Control */

export function startScreenPreview(
  args: StartPreviewArgs,
  onFrame: Channel<ArrayBuffer>
): Promise<StartPreviewResult> {
  return safeInvoke<StartPreviewResult>("start_screen_preview", {
    onFrame,
    serial: args.serial ?? null,
    mode: args.mode ?? null,
    maxSize: args.maxSize ?? null,
    maxFps: args.maxFps ?? null,
    bitRate: args.bitRate ?? null,
  });
}

export function stopScreenPreview(
  sessionId?: string | null
): Promise<boolean> {
  return safeInvoke<boolean>("stop_screen_preview", {
    sessionId: sessionId ?? null,
  });
}

export function takeScreenshot(
  serial?: string | null
): Promise<ScreenshotResult> {
  return safeInvoke<ScreenshotResult>("take_screenshot", {
    serial: serial ?? null,
  });
}

export function sendKeyEvent(
  keyCode: KeyCodeInput,
  serial?: string | null
): Promise<void> {
  return safeInvoke<void>("send_key_event", {
    serial: serial ?? null,
    keyCode,
  });
}

export function sendTextInput(
  text: string,
  serial?: string | null
): Promise<void> {
  return safeInvoke<void>("send_text_input", {
    serial: serial ?? null,
    text,
  });
}

export function sendTap(
  x: number,
  y: number,
  serial?: string | null
): Promise<void> {
  return safeInvoke<void>("send_tap", {
    serial: serial ?? null,
    x,
    y,
  });
}

export function sendSwipe(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  durationMs?: number | null,
  serial?: string | null
): Promise<void> {
  return safeInvoke<void>("send_swipe", {
    serial: serial ?? null,
    x1,
    y1,
    x2,
    y2,
    durationMs: durationMs ?? null,
  });
}

export function onPreviewState(
  handler: (event: PreviewStateEvent) => void
): Promise<UnlistenFn> {
  return safeListen<PreviewStateEvent>(IPC_EVENTS.PREVIEW_STATE, handler);
}

/* 6.2 Milestone 3 — Apps, Sideloader, App Hub, Debloater & Optimizer */

export function listInstalledPackages(
  includeDisabled = true,
  serial?: string | null
): Promise<InstalledPackage[]> {
  return safeInvoke<InstalledPackage[]>("list_installed_packages", {
    serial: serial ?? null,
    includeDisabled,
  });
}

export function inspectLocalApk(
  filePath: string,
  serial?: string | null
): Promise<ApkPreflightInfo> {
  return safeInvoke<ApkPreflightInfo>("inspect_local_apk", {
    filePath,
    serial: serial ?? null,
  });
}

export function installLocalApk(
  filePath: string,
  allowDowngrade = false,
  serial?: string | null
): Promise<ApkInstallResult> {
  return safeInvoke<ApkInstallResult>("install_local_apk", {
    serial: serial ?? null,
    filePath,
    allowDowngrade,
  });
}

export function fetchAppHubCatalog(): Promise<AppHubCatalog> {
  return safeInvoke<AppHubCatalog>("fetch_app_hub_catalog");
}

export function checkAppHubUpdates(
  appIds?: string[] | null,
  serial?: string | null
): Promise<AppHubReleaseInfo[]> {
  return safeInvoke<AppHubReleaseInfo[]>("check_app_hub_updates", {
    serial: serial ?? null,
    appIds: appIds ?? null,
  });
}

export function downloadAndInstallApp(
  appId: string,
  assetUrl: string,
  expectedSha256?: string | null,
  serial?: string | null
): Promise<ApkInstallResult> {
  return safeInvoke<ApkInstallResult>("download_and_install_app", {
    serial: serial ?? null,
    appId,
    assetUrl,
    expectedSha256: expectedSha256 ?? null,
  });
}

export function onInstallProgress(
  handler: (event: InstallProgressEvent) => void
): Promise<UnlistenFn> {
  return safeListen<InstallProgressEvent>(IPC_EVENTS.INSTALL_PROGRESS, handler);
}

export function getDebloatCatalog(): Promise<DebloatCatalog> {
  return safeInvoke<DebloatCatalog>("get_debloat_catalog");
}

export function createDebloatBackup(
  label?: string | null,
  serial?: string | null
): Promise<DebloatBackupMeta> {
  return safeInvoke<DebloatBackupMeta>("create_debloat_backup", {
    serial: serial ?? null,
    label: label ?? null,
  });
}

export function listDebloatBackups(
  serial?: string | null
): Promise<DebloatBackupMeta[]> {
  return safeInvoke<DebloatBackupMeta[]>("list_debloat_backups", {
    serial: serial ?? null,
  });
}

export function disablePackages(
  packageNames: string[],
  confirmCaution = false,
  serial?: string | null
): Promise<PackageBatchResult> {
  return safeInvoke<PackageBatchResult>("disable_packages", {
    serial: serial ?? null,
    packageNames,
    confirmCaution,
  });
}

export function enablePackages(
  packageNames: string[],
  serial?: string | null
): Promise<PackageBatchResult> {
  return safeInvoke<PackageBatchResult>("enable_packages", {
    serial: serial ?? null,
    packageNames,
  });
}

export function restoreDebloatBackup(
  backupId: string,
  serial?: string | null
): Promise<PackageBatchResult> {
  return safeInvoke<PackageBatchResult>("restore_debloat_backup", {
    serial: serial ?? null,
    backupId,
  });
}

export function onDebloatProgress(
  handler: (event: DebloatProgressEvent) => void
): Promise<UnlistenFn> {
  return safeListen<DebloatProgressEvent>(IPC_EVENTS.DEBLOAT_PROGRESS, handler);
}

export function getAnimationScales(
  serial?: string | null
): Promise<AnimationScales> {
  return safeInvoke<AnimationScales>("get_animation_scales", {
    serial: serial ?? null,
  });
}

export function setAnimationScales(
  scales: AnimationScales,
  serial?: string | null
): Promise<AnimationScales> {
  return safeInvoke<AnimationScales>("set_animation_scales", {
    serial: serial ?? null,
    windowScale: scales.windowScale,
    transitionScale: scales.transitionScale,
    animatorScale: scales.animatorScale,
  });
}

export function trimCaches(
  serial?: string | null
): Promise<TrimCachesResult> {
  return safeInvoke<TrimCachesResult>("trim_caches", {
    serial: serial ?? null,
  });
}

/* 6.3 Milestone 4 — Launcher, Wallpaper, Deep-Links & Diagnostics */

export function listLaunchers(serial?: string | null): Promise<LauncherApp[]> {
  return safeInvoke<LauncherApp[]>("list_launchers", {
    serial: serial ?? null,
  });
}

export function setDefaultLauncher(
  packageName: string,
  serial?: string | null
): Promise<SetLauncherResult> {
  return safeInvoke<SetLauncherResult>("set_default_launcher", {
    serial: serial ?? null,
    packageName,
  });
}

export function restoreDefaultLauncher(
  serial?: string | null
): Promise<RestoreLauncherResult> {
  return safeInvoke<RestoreLauncherResult>("restore_default_launcher", {
    serial: serial ?? null,
  });
}

export function setScreensaverOrWallpaper(
  imagePath: string,
  mode: WallpaperMode,
  serial?: string | null
): Promise<WallpaperResult> {
  return safeInvoke<WallpaperResult>("set_screensaver_or_wallpaper", {
    serial: serial ?? null,
    imagePath,
    mode,
  });
}

export function launchDeepLink(
  uri: string,
  preferSmarttube = true,
  serial?: string | null
): Promise<DeepLinkResult> {
  return safeInvoke<DeepLinkResult>("launch_deep_link", {
    serial: serial ?? null,
    uri,
    preferSmarttube,
  });
}

export function exportDiagnosticReport(
  outputPath: string,
  serial?: string | null
): Promise<DiagnosticExportResult> {
  return safeInvoke<DiagnosticExportResult>("export_diagnostic_report", {
    serial: serial ?? null,
    outputPath,
  });
}
