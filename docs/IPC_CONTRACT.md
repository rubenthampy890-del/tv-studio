# TV Studio IPC contract

TV Studio v0.1.0 exposes 44 commands, six JSON events and a binary preview channel through Tauri v2. The [handler list](../src-tauri/src/lib.rs), [frontend bridge](../src/lib/ipc.ts) and [wire types](../src/types/ipc.ts) define the runtime contract. Section 3 mirrors the current device DTOs.

## 1. Serialization Conventions

| Concept | Rust Rule | TypeScript / JSON Representation |
|---|---|---|
| Struct fields | `#[serde(rename_all = "camelCase")]` | `camelCase` keys |
| Device string enums | `#[serde(rename_all = "snake_case")]` | `snake_case` string unions |
| `ErrorCode` enum | `#[serde(rename_all = "SCREAMING_SNAKE_CASE")]` | `SCREAMING_SNAKE_CASE` string unions |
| `Option<T>` | Standard Serde (`null` when `None`) | `T \| null` (optional inputs accept omitted or `null`) |
| Command arguments | Rust `snake_case` parameters | Tauri v2 default `camelCase` keys in `invoke(cmd, args)` |
| Timestamps | `String` (RFC 3339 / ISO-8601 UTC) | `string` (e.g. `"2026-12-20T07:30:00Z"`) |
| Byte sizes | `u64` | `number` |
| Ports | `u16` (`1..=65535`) | `number` |

> **Important:** Tauri v2 maps JavaScript `invoke("cmd", { myArg: 1 })` to Rust `fn cmd(my_arg: i32)`. When a command takes a single structured object, name the Rust parameter `request` and invoke with `{ request: { ... } }`.

---

## 2. Error Contract

Every Tauri command returns `Result<T, IpcError>`. Errors are never serialized as bare strings.

### Rust

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AdbNotFound,
    AdbTimeout,
    AdbCommandFailed,
    InvalidInput,
    PairingFailed,
    ConnectionFailed,
    DeviceUnauthorized,
    DeviceOffline,
    NoActiveDevice,
    DiscoveryFailed,
    TelemetryFailed,
    StorageError,
    NotImplemented,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<String>,
    pub recoverable: bool,
}
```

### TypeScript

```ts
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
```

| Code | When Returned | Recoverable |
|---|---|---|
| `ADB_NOT_FOUND` | Neither bundled sidecar `adb` nor system `adb` in `PATH` exists | `false` (user action required) |
| `ADB_TIMEOUT` | `adb` subprocess exceeded command timeout | `true` |
| `ADB_COMMAND_FAILED` | Non-zero exit code or unparseable output not covered below | `true` |
| `INVALID_INPUT` | Malformed IP/host, port out of `1..=65535`, non-6-digit pairing code, unsafe serial, empty nickname | `true` |
| `PAIRING_FAILED` | Wireless Debugging `adb pair` rejected code or failed handshake | `true` |
| `CONNECTION_FAILED` | `adb connect` refused, unreachable, or timed out | `true` |
| `DEVICE_UNAUTHORIZED` | TV reports `unauthorized` (user must approve USB/Wi-Fi debugging prompt) | `true` |
| `DEVICE_OFFLINE` | TV reports `offline` or dropped mid-command | `true` |
| `NO_ACTIVE_DEVICE` | Command omitted `serial` and no active TV is selected | `true` |
| `DISCOVERY_FAILED` | Complete failure to inspect local network interface or start scan | `true` |
| `TELEMETRY_FAILED` | Required telemetry shell reads failed or returned empty data | `true` |
| `STORAGE_ERROR` | Failed to read or atomically write `devices.json` | `true` |
| `NOT_IMPLEMENTED` | Reserved error code | Depends on command |
| `UNKNOWN` | Unexpected backend or bridge failure | Depends on cause |

## 3. Shared data types

The following Rust types and frontend definitions describe JSON on the wire. The linked modules contain validation and parsing rules.

### 3.1 ADB Sidecar

[adb/sidecar.rs](../src-tauri/src/adb/sidecar.rs)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdbSource {
    Bundled,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbBinaryInfo {
    pub path: String,
    pub source: AdbSource,
    pub version: String,
    pub server_running: bool,
}
```

```ts
export type AdbSource = "bundled" | "system";

export interface AdbBinaryInfo {
  path: string;
  source: AdbSource;
  version: string;
  serverRunning: boolean;
}
```

### 3.2 Pairing & Connection

[adb/pairing.rs](../src-tauri/src/adb/pairing.rs)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    LegacyTcp,
    WirelessTls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdbDeviceState {
    Device,
    Unauthorized,
    Offline,
    Authorizing,
    Connecting,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbDeviceEntry {
    pub serial: String,
    pub state: AdbDeviceState,
    pub model: Option<String>,
    pub device: Option<String>,
    pub product: Option<String>,
    pub transport_id: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub connection_mode: ConnectionMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
    pub host: String,
    pub port: u16,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResult {
    pub success: bool,
    pub host: String,
    pub port: u16,
    pub raw_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub host: String,
    pub port: u16,
    pub mode: ConnectionMode,
    pub set_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectResult {
    pub success: bool,
    pub serial: String,
    pub host: String,
    pub port: u16,
    pub mode: ConnectionMode,
    pub state: AdbDeviceState,
    pub raw_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectResult {
    pub disconnected_serial: Option<String>,
    pub raw_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveConnection {
    pub serial: String,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub mode: ConnectionMode,
    pub state: AdbDeviceState,
    pub model: Option<String>,
    pub connected_at_iso: String,
}
```

```ts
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
```

### 3.3 Discovery

[discovery/mod.rs](../src-tauri/src/discovery/mod.rs)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoverySource {
    TcpScan,
    MdnsConnect,
    MdnsPairing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MdnsServiceKind {
    Connect,
    Pairing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredDevice {
    pub host: String,
    pub port: u16,
    pub source: DiscoverySource,
    pub suggested_mode: ConnectionMode,
    pub service_name: Option<String>,
    pub model_hint: Option<String>,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubnetInfo {
    pub local_ip: String,
    pub cidr: String,
    pub hosts_scanned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdnsServiceEntry {
    pub service_name: String,
    pub kind: MdnsServiceKind,
    pub host: String,
    pub port: u16,
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdnsDiscoveryResult {
    pub services: Vec<MdnsServiceEntry>,
    pub warnings: Vec<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryResult {
    pub devices: Vec<DiscoveredDevice>,
    pub subnet: Option<SubnetInfo>,
    pub warnings: Vec<String>,
    pub duration_ms: u64,
}
```

```ts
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
```

### 3.4 Telemetry

[telemetry/parser.rs](../src-tauri/src/telemetry/parser.rs)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProps {
    pub model: String,
    pub manufacturer: String,
    pub brand: String,
    pub device: String,
    pub android_release: String,
    pub sdk_int: u32,
    pub primary_abi: String,
    pub supported_abis: Vec<String>,
    pub security_patch: Option<String>,
    pub build_display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub ram_total_bytes: u64,
    pub ram_available_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_used_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub mount_point: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f32,
    pub low_space_warning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub width_px: u32,
    pub height_px: u32,
    pub override_width_px: Option<u32>,
    pub override_height_px: Option<u32>,
    pub density_dpi: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceTelemetry {
    pub serial: String,
    pub props: DeviceProps,
    pub memory: MemoryInfo,
    pub storage: StorageInfo,
    pub display: Option<DisplayInfo>,
    pub collected_at_iso: String,
}
```

```ts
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
```

### 3.5 Saved Devices

[devices_store.rs](../src-tauri/src/devices_store.rs)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDevice {
    pub id: String,
    pub nickname: String,
    pub host: String,
    pub port: u16,
    pub last_mode: ConnectionMode,
    pub model: Option<String>,
    pub last_seen_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDeviceRequest {
    pub nickname: String,
    pub host: String,
    pub port: u16,
    pub last_mode: ConnectionMode,
    pub model: Option<String>,
}
```

```ts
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
```

## 4. Device commands

The Rust runtime supplies the application handle and state. Only the keys in the arguments column are sent over IPC. Optional keys can also be null.

### 4.1 ADB runtime

| Command | Args | Returns |
|---|---|---|
| `get_adb_status` | `{}` | `AdbBinaryInfo` |

### 4.2 Discovery

| Command | Args | Returns |
|---|---|---|
| `scan_network` | `{ subnetOverride?: string, timeoutMs?: number }` | `DiscoveryResult` |
| `discover_mdns` | `{ timeoutMs?: number }` | `MdnsDiscoveryResult` |
| `discover_all` | `{ timeoutMs?: number }` | `DiscoveryResult` |

The TCP scan prefers an active private IPv4 route and skips virtual bridges. It checks port 5555 on a /24 with 64 concurrent probes and a default 350 ms timeout per host. The combined scan merges native mDNS results with ADB service listings by host and port. The UI requests 4500 ms for native discovery.

### 4.3 Pairing and connection

| Command | Args | Returns |
|---|---|---|
| `pair_device` | `{ request: PairRequest }` | `PairResult` |
| `connect_device` | `{ request: ConnectRequest }` | `ConnectResult` |
| `disconnect_device` | `{ serial?: string }` | `DisconnectResult` |
| `list_adb_devices` | `{}` | `AdbDeviceEntry[]` |
| `get_active_device` | `{}` | `ActiveConnection or null` |
| `set_active_device` | `{ serial: string }` | `ActiveConnection` |

Wireless debugging uses separate pairing and connection ports. A successful pair does not select a TV. The backend checks the ADB transport after connecting. Only an online device becomes active, unless setActive is false. Disconnecting the active TV clears the selection.

### 4.4 Telemetry

| Command | Args | Returns |
|---|---|---|
| `get_device_telemetry` | `{ serial?: string }` | `DeviceTelemetry` |

A missing or null serial selects the active TV. Without one the call fails with `NO_ACTIVE_DEVICE`. Static properties and display data are cached while memory and storage refresh.

### 4.5 Saved devices

| Command | Args | Returns |
|---|---|---|
| `list_saved_devices` | `{}` | `SavedDevice[]` |
| `save_device` | `{ request: SaveDeviceRequest }` | `SavedDevice` |
| `update_device_nickname` | `{ id: string, nickname: string }` | `SavedDevice` |
| `remove_saved_device` | `{ id: string }` | `boolean` |
| `reconnect_saved_device` | `{ id: string }` | `ConnectResult` |

Saving an existing host and port preserves the record ID. Nicknames are limited to 80 characters. The app data directory contains the saved-device store.

## 5. Device events

| Name | Payload | Trigger |
| --- | --- | --- |
| `tv://connection-changed` | `ActiveConnection` or null | Selection changes or clears |
| `tv://discovery-device-found` | `DiscoveredDevice` | A live probe discovers a service or host |
| `tv://adb-warning` | `AdbWarningPayload` | A recoverable backend warning |

## 6. Preview, apps and customization

### 6.1 Live screen and remote

| Command | Args | Returns |
|---|---|---|
| `start_screen_preview` | `{ onFrame: Channel<ArrayBuffer>, serial?: string, mode?: PreviewMode, maxSize?: number, maxFps?: number, bitRate?: number }` | `StartPreviewResult` |
| `stop_screen_preview` | `{ sessionId?: string }` | `boolean` |
| `take_screenshot` | `{ serial?: string }` | `ScreenshotResult` |
| `send_key_event` | `{ serial?: string, keyCode: KeyCodeInput }` | `void` |
| `send_text_input` | `{ serial?: string, text: string }` | `void` |
| `send_tap` | `{ serial?: string, x: number, y: number }` | `void` |
| `send_swipe` | `{ serial?: string, x1: number, y1: number, x2: number, y2: number, durationMs?: number }` | `void` |

Create a new `Channel<ArrayBuffer>` for each session and attach the handler before invoking `start_screen_preview`. Rust sends one `InvokeResponseBody::Raw` per packet. `tv://preview-state` carries `PreviewStateEvent` with the session ID, state, optional FPS and message. Stop by session ID and discard stale callbacks when switching devices.

| Bytes (end exclusive) | Field | Encoding |
| --- | --- | --- |
| 0 | Format | 0 for Annex-B H.264, 1 for PNG |
| 1 | Flags | Bit 0 indicates a keyframe |
| 2..6 | Width | u32 little endian |
| 6..10 | Height | u32 little endian |
| 10..18 | Sequence | u64 little endian |
| 18..end | Payload | 1 byte through 8 MiB |

The TV-side [scrcpy 5.1 protocol](https://github.com/Genymobile/scrcpy/blob/v5.1/server/src/main/java/com/genymobile/scrcpy/device/Streamer.java) uses big-endian fields. After the tunnel dummy byte, Rust consumes 64 bytes of device name, 4 bytes of codec ID, then 12 bytes of session metadata. Later session records change dimensions without a payload. Bit 63 marks session metadata, bit 62 marks codec configuration and bit 61 marks keyframes. Rust translates the packets to the 18-byte format above.

### 6.2 Milestone 3 - Debloater, App Manager, Sideloader & App Hub

| Command | Args | Returns |
|---|---|---|
| `list_installed_packages` | `{ serial?: string, includeDisabled?: boolean }` | `InstalledPackage[]` |
| `get_debloat_catalog` | `{}` | `DebloatCatalog` (reads bundled `resources/catalogs/debloat.json`) |
| `create_debloat_backup` | `{ serial?: string, label?: string }` | `DebloatBackupMeta` |
| `list_debloat_backups` | `{ serial?: string }` | `DebloatBackupMeta[]` |
| `disable_packages` | `{ serial?: string, packageNames: string[], confirmCaution?: boolean }` | `PackageBatchResult` (refuses `protected` packages; auto-creates backup first; uses `pm disable-user --user 0`) |
| `enable_packages` | `{ serial?: string, packageNames: string[] }` | `PackageBatchResult` |
| `restore_debloat_backup` | `{ serial?: string, backupId: string }` | `PackageBatchResult` |
| `inspect_local_apk` | `{ serial?: string, filePath: string }` | `ApkPreflightInfo` |
| `install_local_apk` | `{ serial?: string, filePath: string, allowDowngrade?: boolean }` | `ApkInstallResult` |
| `fetch_app_hub_catalog` | `{}` | `AppHubCatalog` (reads bundled `resources/catalogs/apps.json`) |
| `check_app_hub_updates` | `{ serial?: string, appIds?: string[] }` | `AppHubReleaseInfo[]` (GitHub Releases API, ABI-aware asset matching) |
| `download_and_install_app` | `{ serial?: string, appId: string, assetUrl: string, expectedSha256?: string }` | `ApkInstallResult` |
| `get_animation_scales` | `{ serial?: string }` | `AnimationScales` |
| `set_animation_scales` | `{ serial?: string, windowScale: number, transitionScale: number, animatorScale: number }` | `AnimationScales` |
| `trim_caches` | `{ serial?: string }` | `TrimCachesResult` |

`tv://install-progress` carries `InstallProgressEvent`. `tv://debloat-progress` carries `DebloatProgressEvent`.

### 6.3 Milestone 4 - Launcher, Wallpaper, Deep-Links & Diagnostics

| Command | Args | Returns |
|---|---|---|
| `list_launchers` | `{ serial?: string }` | `LauncherApp[]` |
| `set_default_launcher` | `{ serial?: string, packageName: string }` | `SetLauncherResult` |
| `restore_default_launcher` | `{ serial?: string }` | `RestoreLauncherResult` |
| `set_screensaver_or_wallpaper` | `{ serial?: string, imagePath: string, mode: "wallpaper" \| "screensaver" }` | `WallpaperResult` |
| `launch_deep_link` | `{ serial?: string, uri: string, preferSmarttube?: boolean }` | `DeepLinkResult` |
| `export_diagnostic_report` | `{ serial?: string, outputPath: string }` | `DiagnosticExportResult` (redacts local network/pairing secrets) |

---

## 7. Security & Privacy Invariants

1. **No shell interpolation:** Every `adb` call passes discrete argument strings to `tokio::process::Command::args`. Never invoke `sh -c` or `cmd /C` with user-supplied data.
2. **Backend validation:** All `host`, `port`, `code`, `serial`, and `nickname` inputs are validated in Rust even if validated in the UI.
3. **Protected packages:** M3 `disable_packages` MUST unconditionally reject any package marked `risk: "protected"` in `resources/catalogs/debloat.json`.
4. **Local-only state:** Zero analytics or telemetry. Outbound network access is restricted to:
   - App Hub GitHub Releases API (user-opened / manual refresh)
   - Local discovery, ADB and user-selected official download pages
   - User-initiated APK download from matched release URL
5. **Pairing codes:** Never persist the 6-digit Wireless Debugging pairing code to disk or logs.
