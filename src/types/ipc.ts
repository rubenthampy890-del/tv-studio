/**
 * TV Studio — Milestone 1 IPC Contract Types
 * Exact mirror of docs/IPC_CONTRACT.md (v1.0.0).
 */

export type ErrorCode =
  | "ADB_NOT_FOUND"
  | "ADB_TIMEOUT"
  | "ADB_COMMAND_FAILED"
  | "INVALID_INPUT"
  | "PAIRING_FAILED"
  | "CONNECTION_FAILED"
  | "DEVICE_UNAUTHORIZED"
  | "DEVICE_OFFLINE"
  | "NO_ACTIVE_DEVICE"
  | "DISCOVERY_FAILED"
  | "TELEMETRY_FAILED"
  | "STORAGE_ERROR"
  | "NOT_IMPLEMENTED"
  | "UNKNOWN";

export interface IpcError {
  code: ErrorCode;
  message: string;
  detail: string | null;
  recoverable: boolean;
}

/* 3.1 ADB Sidecar */

export type AdbSource = "bundled" | "system";

export interface AdbBinaryInfo {
  path: string;
  source: AdbSource;
  version: string;
  serverRunning: boolean;
}

/* 3.2 Pairing & Connection */

export type ConnectionMode = "legacy_tcp" | "wireless_tls";

export type AdbDeviceState =
  | "device"
  | "unauthorized"
  | "offline"
  | "authorizing"
  | "connecting"
  | "unknown";

export interface AdbDeviceEntry {
  serial: string;
  state: AdbDeviceState;
  model: string | null;
  device: string | null;
  product: string | null;
  transportId: string | null;
  host: string | null;
  port: number | null;
  connectionMode: ConnectionMode;
}

export interface PairRequest {
  host: string;
  port: number;
  code: string;
}

export interface PairResult {
  success: boolean;
  host: string;
  port: number;
  rawMessage: string;
}

export interface ConnectRequest {
  host: string;
  port: number;
  mode: ConnectionMode;
  setActive?: boolean | null;
}

export interface ConnectResult {
  success: boolean;
  serial: string;
  host: string;
  port: number;
  mode: ConnectionMode;
  state: AdbDeviceState;
  rawMessage: string;
}

export interface DisconnectResult {
  disconnectedSerial: string | null;
  rawMessage: string;
}

export interface ActiveConnection {
  serial: string;
  host: string | null;
  port: number | null;
  mode: ConnectionMode;
  state: AdbDeviceState;
  model: string | null;
  connectedAtIso: string;
}

/* 3.3 Discovery */

export type DiscoverySource = "tcp_scan" | "mdns_connect" | "mdns_pairing";
export type MdnsServiceKind = "connect" | "pairing";

export interface DiscoveredDevice {
  host: string;
  port: number;
  source: DiscoverySource;
  suggestedMode: ConnectionMode;
  serviceName: string | null;
  modelHint: string | null;
  latencyMs: number | null;
}

export interface SubnetInfo {
  localIp: string;
  cidr: string;
  hostsScanned: number;
}

export interface MdnsServiceEntry {
  serviceName: string;
  kind: MdnsServiceKind;
  host: string;
  port: number;
  properties: Record<string, string>;
}

export interface MdnsDiscoveryResult {
  services: MdnsServiceEntry[];
  warnings: string[];
  durationMs: number;
}

export interface DiscoveryResult {
  devices: DiscoveredDevice[];
  subnet: SubnetInfo | null;
  warnings: string[];
  durationMs: number;
}

/* 3.4 Telemetry */

export interface DeviceProps {
  model: string;
  manufacturer: string;
  brand: string;
  device: string;
  androidRelease: string;
  sdkInt: number;
  primaryAbi: string;
  supportedAbis: string[];
  securityPatch: string | null;
  buildDisplay: string | null;
}

export interface MemoryInfo {
  ramTotalBytes: number;
  ramAvailableBytes: number;
  ramUsedBytes: number;
  ramUsedPercent: number;
  swapTotalBytes: number;
  swapFreeBytes: number;
  swapUsedBytes: number;
}

export interface StorageInfo {
  mountPoint: string;
  totalBytes: number;
  usedBytes: number;
  availableBytes: number;
  usedPercent: number;
  lowSpaceWarning: boolean;
}

export interface DisplayInfo {
  widthPx: number;
  heightPx: number;
  overrideWidthPx: number | null;
  overrideHeightPx: number | null;
  densityDpi: number | null;
}

export interface DeviceTelemetry {
  serial: string;
  props: DeviceProps;
  memory: MemoryInfo;
  storage: StorageInfo;
  display: DisplayInfo | null;
  collectedAtIso: string;
}

/* 3.5 Saved Devices */

export interface SavedDevice {
  id: string;
  nickname: string;
  host: string;
  port: number;
  lastMode: ConnectionMode;
  model: string | null;
  lastSeenIso: string;
}

export interface SaveDeviceRequest {
  nickname: string;
  host: string;
  port: number;
  lastMode: ConnectionMode;
  model?: string | null;
}

/* 5. Events */

export interface AdbWarningPayload {
  code: ErrorCode;
  message: string;
  timestampIso: string;
}

export const IPC_EVENTS = {
  CONNECTION_CHANGED: "tv://connection-changed",
  DISCOVERY_DEVICE_FOUND: "tv://discovery-device-found",
  ADB_WARNING: "tv://adb-warning",
  PREVIEW_STATE: "tv://preview-state",
  INSTALL_PROGRESS: "tv://install-progress",
  DEBLOAT_PROGRESS: "tv://debloat-progress",
} as const;

/* 6.1 Milestone 2 — Live Screen Preview & Remote Control */

export type PreviewMode = "scrcpy" | "screencap_fallback";

export type PreviewStateKind =
  | "starting"
  | "streaming"
  | "fallback"
  | "drm_blocked"
  | "stopped"
  | "error";

export type PreviewFrameFormat = "h264" | "png";

export interface StartPreviewArgs {
  serial?: string | null | undefined;
  mode?: PreviewMode | null | undefined;
  maxSize?: number | null | undefined;
  maxFps?: number | null | undefined;
  bitRate?: number | null | undefined;
}

export interface StartPreviewResult {
  sessionId: string;
  activeMode: PreviewMode;
}

export interface PreviewStateEvent {
  sessionId: string;
  state: PreviewStateKind;
  fps: number | null;
  message: string | null;
}

/** Decoded view of an 18-byte little-endian binary preview frame from `Channel<ArrayBuffer>`. */
export interface BinaryPreviewFrame {
  format: PreviewFrameFormat;
  isKeyframe: boolean;
  width: number;
  height: number;
  sequence: number;
  /** Zero-copy view into the underlying ArrayBuffer starting at byte 18. */
  payload: Uint8Array;
}

export interface ScreenshotResult {
  savedPath: string;
  widthPx: number;
  heightPx: number;
}

export type RemoteKeyName =
  | "UP"
  | "DOWN"
  | "LEFT"
  | "RIGHT"
  | "OK"
  | "ENTER"
  | "DPAD_CENTER"
  | "BACK"
  | "HOME"
  | "MENU"
  | "VOL_UP"
  | "VOL_DOWN"
  | "MUTE"
  | "POWER"
  | "PLAY_PAUSE"
  | "REWIND"
  | "FAST_FORWARD"
  | "SEARCH"
  | "SETTINGS"
  | "CHANNEL_UP"
  | "CHANNEL_DOWN"
  | "DEL"
  | "SPACE";

export type KeyCodeInput = number | RemoteKeyName | string;

/* 6.2 Milestone 3 — Apps, Sideloader, App Hub, Debloater & Optimizer */

export type PackageRisk = "safe" | "caution" | "protected" | "unknown";
export type RiskLevel = "safe" | "caution" | "protected";

export interface InstalledPackage {
  packageName: string;
  label: string | null;
  versionName: string | null;
  enabled: boolean;
  isSystem: boolean;
  risk: PackageRisk;
}

export interface ApkPreflightInfo {
  fileName: string;
  fileSizeBytes: number;
  detectedAbis: string[];
  compatible: boolean;
  compatibilityNote: string;
  willTrimCaches: boolean;
}

export interface ApkInstallResult {
  installed: boolean;
  packageName: string | null;
  trimmedCaches: boolean;
  preflight: ApkPreflightInfo;
  message: string;
}

export type InstallProgressPhase =
  | "downloading"
  | "verifying"
  | "installing"
  | "done"
  | "error";

export interface InstallProgressEvent {
  jobId: string;
  phase: InstallProgressPhase;
  progressPercent: number | null;
  message: string;
}

export interface AppHubAssetMatching {
  preferredPatterns: string[];
  excludePatterns: string[];
  abiPatterns: Record<string, string>;
}

export interface AppHubEntry {
  id: string;
  name: string;
  packageId: string;
  category: string;
  summary: string;
  description: string;
  license: string;
  githubRepo: string | null;
  homepage: string;
  officialDownloadUrl: string;
  hasGithubReleaseApks: boolean;
  releaseChannel: string;
  assetMatching: AppHubAssetMatching;
  sha256Source: string;
  minAndroidSdk: number;
  tvLeanbackNative: boolean;
  needsVerification: boolean;
  verifyNote?: string | null | undefined;
}

export interface AppHubCatalog {
  schemaVersion: number;
  updatedAt: string;
  notes?: string | null | undefined;
  apps: AppHubEntry[];
}

export interface AppHubAssetInfo {
  name: string;
  downloadUrl: string;
  sizeBytes: number;
  matchedAbi: string | null;
  sha256: string | null;
}

export interface AppHubReleaseInfo {
  appId: string;
  available: boolean;
  tagName: string | null;
  releaseUrl: string | null;
  publishedAt: string | null;
  matchedAsset: AppHubAssetInfo | null;
  error: string | null;
}

export interface DebloatCategory {
  id: string;
  label: string;
  description: string;
}

export interface DebloatPackageEntry {
  packageId: string;
  label: string;
  category: string;
  vendor: string;
  risk: RiskLevel;
  description: string;
  impact: string;
  reversible: boolean;
  requiresFallbackLauncher: boolean;
  recommendedCommand: string | null;
}

export interface DebloatCatalog {
  schemaVersion: number;
  updatedAt: string;
  safetyNotes: string[];
  categories: DebloatCategory[];
  packages: DebloatPackageEntry[];
}

export interface DebloatBackupMeta {
  id: string;
  serial: string;
  label: string;
  createdAtIso: string;
  disabledCount: number;
  enabledCount: number;
}

export interface PackageBatchFailure {
  packageName: string;
  message: string;
}

export interface PackageBatchResult {
  succeeded: string[];
  failed: PackageBatchFailure[];
  backupId: string | null;
}

export interface DebloatProgressEvent {
  jobId: string;
  currentPackage: string;
  completed: number;
  total: number;
}

export interface AnimationScales {
  windowScale: number;
  transitionScale: number;
  animatorScale: number;
}

export interface TrimCachesResult {
  trimmed: boolean;
  availableBeforeBytes: number;
  availableAfterBytes: number;
  freedBytes: number;
}

/* 6.3 Milestone 4 — Launcher, Wallpaper, Deep-Links & Diagnostics */

export interface LauncherApp {
  packageName: string;
  activityComponent: string;
  label: string;
  isDefault: boolean;
  isStock: boolean;
}

export interface SetLauncherResult {
  previousDefault: string | null;
  activeDefault: string;
}

export interface RestoreLauncherResult {
  activeDefault: string;
}

export type WallpaperMode = "wallpaper" | "screensaver";

export interface WallpaperResult {
  applied: boolean;
  remotePath: string;
  widthPx: number;
  heightPx: number;
  message: string;
}

export interface DeepLinkResult {
  launched: boolean;
  finalUri: string;
  targetPackage: string | null;
}

export interface DiagnosticExportResult {
  savedPath: string;
}

/* Navigation & Theme UI types */

export type NavView =
  | "live"
  | "discovery"
  | "system"
  | "apps"
  | "debloat"
  | "optimize"
  | "customize"
  | "settings";

export type ThemeMode = "system" | "light" | "dark";
