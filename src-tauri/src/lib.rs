pub mod adb;
pub mod apps;
pub mod customize;
pub mod debloat;
pub mod devices_store;
pub mod discovery;
pub mod preview;
pub mod remote;
pub mod telemetry;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager, State};

use adb::{
    infer_connection_mode, parse_endpoint_from_serial, validate_serial, ActiveConnection,
    AdbBinaryInfo, AdbDeviceEntry, AdbDeviceState, AdbError, AdbRunner, ConnectRequest,
    ConnectResult, DisconnectResult, PairRequest, PairResult,
};
use apps::packages::{PackageCatalogHint, PackageRisk};
use apps::{
    AnimationScales, ApkInstallResult, ApkPreflightInfo, AppHubCatalog, AppHubReleaseInfo,
    AppsError, InstallProgressEvent, InstalledPackage, TrimCachesResult,
};
use customize::{
    ApplyWallpaperResult, CustomizeError, ExportDiagnosticResult, LaunchDeepLinkResult,
    LauncherApp, RestoreLauncherResult, SetLauncherResult, WallpaperMode,
};
use debloat::{
    DebloatBackupMeta, DebloatCatalog, DebloatError, DebloatProgressEvent, PackageBatchResult,
};
use devices_store::{DevicesStore, SaveDeviceRequest, SavedDevice, StoreError};
use discovery::{DiscoveredDevice, DiscoveryResult, MdnsDiscoveryResult};
use preview::{
    PreviewError, PreviewManager, PreviewMode, PreviewStateEvent, StartPreviewRequest,
    StartPreviewResult,
};
use remote::{KeyCodeInput, RemoteError, ScreenshotResult};
use telemetry::{DeviceTelemetry, TelemetryError};

pub const EVENT_CONNECTION_CHANGED: &str = "tv://connection-changed";
pub const EVENT_DISCOVERY_DEVICE_FOUND: &str = "tv://discovery-device-found";
pub const EVENT_ADB_WARNING: &str = "tv://adb-warning";
pub const EVENT_PREVIEW_STATE: &str = "tv://preview-state";
pub const EVENT_INSTALL_PROGRESS: &str = "tv://install-progress";
pub const EVENT_DEBLOAT_PROGRESS: &str = "tv://debloat-progress";
const PREVIEW_STOP_TIMEOUT: Duration = Duration::from_secs(3);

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

impl ErrorCode {
    fn from_wire_str(code: &str) -> Self {
        match code {
            "ADB_NOT_FOUND" => ErrorCode::AdbNotFound,
            "ADB_TIMEOUT" => ErrorCode::AdbTimeout,
            "ADB_COMMAND_FAILED" => ErrorCode::AdbCommandFailed,
            "INVALID_INPUT" => ErrorCode::InvalidInput,
            "PAIRING_FAILED" => ErrorCode::PairingFailed,
            "CONNECTION_FAILED" => ErrorCode::ConnectionFailed,
            "DEVICE_UNAUTHORIZED" => ErrorCode::DeviceUnauthorized,
            "DEVICE_OFFLINE" => ErrorCode::DeviceOffline,
            "NO_ACTIVE_DEVICE" => ErrorCode::NoActiveDevice,
            "DISCOVERY_FAILED" => ErrorCode::DiscoveryFailed,
            "TELEMETRY_FAILED" => ErrorCode::TelemetryFailed,
            "STORAGE_ERROR" => ErrorCode::StorageError,
            "NOT_IMPLEMENTED" => ErrorCode::NotImplemented,
            _ => ErrorCode::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<String>,
    pub recoverable: bool,
}

impl IpcError {
    pub fn new(
        code: ErrorCode,
        message: impl Into<String>,
        detail: Option<String>,
        recoverable: bool,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            detail,
            recoverable,
        }
    }
}

impl From<AdbError> for IpcError {
    fn from(err: AdbError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = err.detail();
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

impl From<TelemetryError> for IpcError {
    fn from(err: TelemetryError) -> Self {
        match err {
            TelemetryError::Adb(adb_err) => IpcError::from(adb_err),
            TelemetryError::Parse(msg) => {
                IpcError::new(ErrorCode::TelemetryFailed, msg, None, true)
            }
        }
    }
}

impl From<StoreError> for IpcError {
    fn from(err: StoreError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        Self::new(code, err.to_string(), None, true)
    }
}

impl From<RemoteError> for IpcError {
    fn from(err: RemoteError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = match &err {
            RemoteError::Adb(adb_err) => adb_err.detail(),
            _ => None,
        };
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

impl From<PreviewError> for IpcError {
    fn from(err: PreviewError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = err.detail();
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

impl From<DebloatError> for IpcError {
    fn from(err: DebloatError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = err.detail();
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

impl From<CustomizeError> for IpcError {
    fn from(err: CustomizeError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = err.detail();
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

impl From<AppsError> for IpcError {
    fn from(err: AppsError) -> Self {
        let code = ErrorCode::from_wire_str(err.error_code_str());
        let recoverable = err.is_recoverable();
        let detail = match &err {
            AppsError::Adb(adb_err) => adb_err.detail(),
            _ => None,
        };
        Self::new(code, err.to_string(), detail, recoverable)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdbWarningPayload {
    code: ErrorCode,
    message: String,
    timestamp_iso: String,
}

pub struct AppState {
    app_data_dir: PathBuf,
    resource_dir: Option<PathBuf>,
    active_device: Mutex<Option<ActiveConnection>>,
    devices_store: DevicesStore,
    preview_manager: PreviewManager,
}

impl AppState {
    fn new(app_data_dir: PathBuf, resource_dir: Option<PathBuf>) -> Self {
        let devices_store = DevicesStore::new(&app_data_dir);
        Self {
            app_data_dir,
            resource_dir,
            active_device: Mutex::new(None),
            devices_store,
            preview_manager: PreviewManager::new(),
        }
    }

    fn backups_dir(&self) -> PathBuf {
        self.app_data_dir.join("backups")
    }

    fn adb_runner(&self) -> Result<AdbRunner, IpcError> {
        AdbRunner::from_system_or_bundled(self.resource_dir.as_deref()).map_err(IpcError::from)
    }

    fn get_active(&self) -> Result<Option<ActiveConnection>, IpcError> {
        self.active_device
            .lock()
            .map(|guard| guard.clone())
            .map_err(|_| {
                IpcError::new(
                    ErrorCode::Unknown,
                    "Active device state lock poisoned.",
                    None,
                    false,
                )
            })
    }

    fn set_active(&self, connection: Option<ActiveConnection>) -> Result<(), IpcError> {
        let mut guard = self.active_device.lock().map_err(|_| {
            IpcError::new(
                ErrorCode::Unknown,
                "Active device state lock poisoned.",
                None,
                false,
            )
        })?;
        *guard = connection;
        Ok(())
    }

    fn resolve_target_serial(&self, serial: Option<String>) -> Result<String, IpcError> {
        match serial {
            Some(s) => validate_serial(&s).map_err(IpcError::from),
            None => self
                .get_active()?
                .map(|active| active.serial)
                .ok_or_else(|| {
                    IpcError::new(
                        ErrorCode::NoActiveDevice,
                        "No active TV is selected. Connect to a TV first.",
                        None,
                        true,
                    )
                }),
        }
    }
}

fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn emit_connection_changed(app: &AppHandle, connection: Option<&ActiveConnection>) {
    let _ = app.emit(EVENT_CONNECTION_CHANGED, connection);
}

fn emit_adb_warning(app: &AppHandle, code: ErrorCode, message: String) {
    let _ = app.emit(
        EVENT_ADB_WARNING,
        AdbWarningPayload {
            code,
            message,
            timestamp_iso: now_iso(),
        },
    );
}

fn discovery_callback(app: &AppHandle) -> discovery::DeviceFoundCallback {
    let handle = app.clone();
    Arc::new(move |device: DiscoveredDevice| {
        let _ = handle.emit(EVENT_DISCOVERY_DEVICE_FOUND, device);
    })
}

fn debloat_progress_callback(app: &AppHandle) -> debloat::DebloatProgressCallback {
    let handle = app.clone();
    Arc::new(move |event: DebloatProgressEvent| {
        let _ = handle.emit(EVENT_DEBLOAT_PROGRESS, event);
    })
}

fn install_progress_callback(app: &AppHandle) -> apps::InstallProgressCallback {
    let handle = app.clone();
    Arc::new(move |event: InstallProgressEvent| {
        let _ = handle.emit(EVENT_INSTALL_PROGRESS, event);
    })
}

fn build_package_catalog_hints(
    resource_dir: Option<&std::path::Path>,
) -> Option<BTreeMap<String, PackageCatalogHint>> {
    let catalog = debloat::load_debloat_catalog(resource_dir).ok()?;
    let mut map = BTreeMap::new();
    for entry in catalog.packages {
        let risk = match entry.risk {
            debloat::RiskLevel::Safe => PackageRisk::Safe,
            debloat::RiskLevel::Caution => PackageRisk::Caution,
            debloat::RiskLevel::Protected => PackageRisk::Protected,
        };
        map.insert(
            entry.package_id,
            PackageCatalogHint {
                label: entry.label,
                risk,
            },
        );
    }
    Some(map)
}

async fn fetch_device_install_context(runner: &AdbRunner, serial: &str) -> (Vec<String>, bool) {
    match telemetry::collect_telemetry(runner, serial).await {
        Ok(tel) => (tel.props.supported_abis, tel.storage.low_space_warning),
        Err(_) => (Vec::new(), false),
    }
}

async fn perform_connect(
    app: &AppHandle,
    state: &AppState,
    request: ConnectRequest,
) -> Result<ConnectResult, IpcError> {
    let runner = state.adb_runner()?;
    let result = adb::connect_device(&runner, &request).await?;
    let should_activate = request.set_active.unwrap_or(true);

    if result.state == AdbDeviceState::Device {
        let model = adb::list_devices(&runner).await.ok().and_then(|devices| {
            devices
                .into_iter()
                .find(|d| d.serial == result.serial)
                .and_then(|d| d.model)
        });

        let _ = state.devices_store.touch_last_seen(
            &result.host,
            result.port,
            result.mode,
            model.as_deref(),
        );

        if should_activate {
            if let Ok(Some(prev)) = state.get_active() {
                if prev.serial != result.serial {
                    state
                        .preview_manager
                        .stop_session_and_wait(None, PREVIEW_STOP_TIMEOUT)
                        .await;
                    telemetry::invalidate_telemetry_cache(Some(&prev.serial));
                }
            }
            let active = ActiveConnection {
                serial: result.serial.clone(),
                host: Some(result.host.clone()),
                port: Some(result.port),
                mode: result.mode,
                state: result.state,
                model,
                connected_at_iso: now_iso(),
            };
            state.set_active(Some(active.clone()))?;
            emit_connection_changed(app, Some(&active));
        }
    }

    Ok(result)
}

#[tauri::command]
async fn get_adb_status(state: State<'_, AppState>) -> Result<AdbBinaryInfo, IpcError> {
    adb::probe_adb_info(state.resource_dir.as_deref())
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn scan_network(
    app: AppHandle,
    subnet_override: Option<String>,
    timeout_ms: Option<u64>,
) -> Result<DiscoveryResult, IpcError> {
    let cb = discovery_callback(&app);
    discovery::scanner::scan_subnet(subnet_override.as_deref(), timeout_ms, Some(cb))
        .await
        .map_err(|msg| IpcError::new(ErrorCode::DiscoveryFailed, msg, None, true))
}

#[tauri::command]
async fn discover_mdns(
    app: AppHandle,
    timeout_ms: Option<u64>,
) -> Result<MdnsDiscoveryResult, IpcError> {
    let cb = discovery_callback(&app);
    let result = discovery::mdns::discover_mdns(timeout_ms, Some(cb)).await;
    for warning in &result.warnings {
        emit_adb_warning(&app, ErrorCode::DiscoveryFailed, warning.clone());
    }
    Ok(result)
}

#[tauri::command]
async fn discover_all(
    app: AppHandle,
    state: State<'_, AppState>,
    timeout_ms: Option<u64>,
) -> Result<DiscoveryResult, IpcError> {
    let cb = discovery_callback(&app);
    let scan = discovery::discover_all(timeout_ms, Some(cb));
    let cached = async {
        let runner = state.adb_runner().ok()?;
        let output = runner
            .run_with_timeout(&["mdns", "services"], Duration::from_secs(3))
            .await
            .ok()?;
        Some(discovery::mdns::parse_adb_services(&output.stdout))
    };
    let (scan, cached) = tokio::join!(scan, cached);
    let extras = cached.unwrap_or_default();
    let mut result = match scan {
        Ok(result) => result,
        Err(msg) if extras.is_empty() => {
            return Err(IpcError::new(ErrorCode::DiscoveryFailed, msg, None, true))
        }
        Err(msg) => DiscoveryResult {
            devices: Vec::new(),
            subnet: None,
            warnings: vec![msg],
            duration_ms: 0,
        },
    };
    result.devices = discovery::merge_discovered_devices(result.devices, extras);
    for warning in &result.warnings {
        emit_adb_warning(&app, ErrorCode::DiscoveryFailed, warning.clone());
    }
    Ok(result)
}

#[tauri::command]
async fn pair_device(
    state: State<'_, AppState>,
    request: PairRequest,
) -> Result<PairResult, IpcError> {
    let runner = state.adb_runner()?;
    adb::pair_device(&runner, &request)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn connect_device(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ConnectRequest,
) -> Result<ConnectResult, IpcError> {
    perform_connect(&app, &state, request).await
}

#[tauri::command]
async fn disconnect_device(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<DisconnectResult, IpcError> {
    let should_clear = match &serial {
        None => true,
        Some(target) => state
            .get_active()?
            .map(|active| active.serial == *target)
            .unwrap_or(false),
    };

    if should_clear {
        state
            .preview_manager
            .stop_session_and_wait(None, PREVIEW_STOP_TIMEOUT)
            .await;
    }

    let runner = state.adb_runner()?;
    let result = adb::disconnect_device(&runner, serial.as_deref()).await?;

    if should_clear {
        telemetry::invalidate_telemetry_cache(serial.as_deref());
        state.set_active(None)?;
        emit_connection_changed(&app, None);
    }

    Ok(result)
}

#[tauri::command]
async fn list_adb_devices(state: State<'_, AppState>) -> Result<Vec<AdbDeviceEntry>, IpcError> {
    let runner = state.adb_runner()?;
    adb::list_devices(&runner).await.map_err(IpcError::from)
}

#[tauri::command]
async fn get_active_device(
    state: State<'_, AppState>,
) -> Result<Option<ActiveConnection>, IpcError> {
    state.get_active()
}

#[tauri::command]
async fn set_active_device(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: String,
) -> Result<ActiveConnection, IpcError> {
    let clean_serial = validate_serial(&serial)?;
    let runner = state.adb_runner()?;
    let devices = adb::list_devices(&runner).await?;

    let entry = devices
        .into_iter()
        .find(|d| d.serial == clean_serial)
        .ok_or_else(|| {
            IpcError::new(
                ErrorCode::ConnectionFailed,
                format!("Device '{clean_serial}' is not currently connected."),
                None,
                true,
            )
        })?;

    match entry.state {
        AdbDeviceState::Unauthorized => {
            return Err(IpcError::new(
                ErrorCode::DeviceUnauthorized,
                format!(
                    "Device '{clean_serial}' is unauthorized. Approve the debugging prompt on your TV."
                ),
                None,
                true,
            ));
        }
        AdbDeviceState::Offline => {
            return Err(IpcError::new(
                ErrorCode::DeviceOffline,
                format!("Device '{clean_serial}' is offline. Reconnect and try again."),
                None,
                true,
            ));
        }
        _ => {}
    }

    let (host, port) = if entry.host.is_some() || entry.port.is_some() {
        (entry.host, entry.port)
    } else {
        parse_endpoint_from_serial(&entry.serial)
    };
    let mode = infer_connection_mode(&entry.serial, port);

    let active = ActiveConnection {
        serial: entry.serial,
        host,
        port,
        mode,
        state: entry.state,
        model: entry.model,
        connected_at_iso: now_iso(),
    };

    if let Ok(Some(prev)) = state.get_active() {
        if prev.serial != active.serial {
            state
                .preview_manager
                .stop_session_and_wait(None, PREVIEW_STOP_TIMEOUT)
                .await;
            telemetry::invalidate_telemetry_cache(Some(&prev.serial));
        }
    }
    state.set_active(Some(active.clone()))?;
    emit_connection_changed(&app, Some(&active));
    Ok(active)
}

#[tauri::command]
async fn get_device_telemetry(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<DeviceTelemetry, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    telemetry::collect_telemetry(&runner, &target_serial)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn start_screen_preview(
    app: AppHandle,
    state: State<'_, AppState>,
    on_frame: Channel<InvokeResponseBody>,
    serial: Option<String>,
    mode: Option<PreviewMode>,
    max_size: Option<u32>,
    max_fps: Option<u32>,
    bit_rate: Option<u32>,
) -> Result<StartPreviewResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let request = StartPreviewRequest {
        serial: Some(target_serial.clone()),
        mode,
        max_size,
        max_fps,
        bit_rate,
    };

    let state_handle = app.clone();
    let on_state = Arc::new(move |event: PreviewStateEvent| {
        let _ = state_handle.emit(EVENT_PREVIEW_STATE, event);
    });
    let on_frame_cb: preview::PreviewFrameCallback = Arc::new(move |bytes: Vec<u8>| {
        let _ = on_frame.send(InvokeResponseBody::Raw(bytes));
    });

    state
        .preview_manager
        .start_session(
            runner,
            state.resource_dir.clone(),
            target_serial,
            request,
            on_state,
            on_frame_cb,
        )
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn stop_screen_preview(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> Result<bool, IpcError> {
    Ok(state.preview_manager.stop_session(session_id.as_deref()))
}

#[tauri::command]
async fn take_screenshot(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<ScreenshotResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let save_dir = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().download_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| {
            IpcError::new(
                ErrorCode::StorageError,
                format!("Failed to resolve screenshot directory: {e}"),
                None,
                true,
            )
        })?;
    remote::take_screenshot(&runner, &target_serial, &save_dir)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn send_key_event(
    state: State<'_, AppState>,
    serial: Option<String>,
    key_code: KeyCodeInput,
) -> Result<(), IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    remote::send_key_event(&runner, &target_serial, &key_code)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn send_text_input(
    state: State<'_, AppState>,
    serial: Option<String>,
    text: String,
) -> Result<(), IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    remote::send_text_input(&runner, &target_serial, &text)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn send_tap(
    state: State<'_, AppState>,
    serial: Option<String>,
    x: f64,
    y: f64,
) -> Result<(), IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    remote::send_tap(&runner, &target_serial, x, y)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn send_swipe(
    state: State<'_, AppState>,
    serial: Option<String>,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    duration_ms: Option<u32>,
) -> Result<(), IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    remote::send_swipe(&runner, &target_serial, x1, y1, x2, y2, duration_ms)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn list_installed_packages(
    state: State<'_, AppState>,
    serial: Option<String>,
    include_disabled: Option<bool>,
) -> Result<Vec<InstalledPackage>, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let hints = build_package_catalog_hints(state.resource_dir.as_deref());
    apps::list_installed_packages(
        &runner,
        &target_serial,
        include_disabled.unwrap_or(true),
        hints.as_ref(),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn inspect_local_apk(
    state: State<'_, AppState>,
    file_path: String,
    serial: Option<String>,
) -> Result<ApkPreflightInfo, IpcError> {
    let (supported_abis, low_space_warning) = match state.resolve_target_serial(serial) {
        Ok(target_serial) => match state.adb_runner() {
            Ok(runner) => fetch_device_install_context(&runner, &target_serial).await,
            Err(_) => (Vec::new(), false),
        },
        Err(_) => (Vec::new(), false),
    };
    apps::inspect_local_apk(
        std::path::Path::new(&file_path),
        &supported_abis,
        low_space_warning,
    )
    .map_err(IpcError::from)
}

#[tauri::command]
async fn install_local_apk(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
    file_path: String,
    allow_downgrade: Option<bool>,
) -> Result<ApkInstallResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let (supported_abis, low_space_warning) =
        fetch_device_install_context(&runner, &target_serial).await;
    let on_progress = install_progress_callback(&app);
    apps::install_local_apk(
        &runner,
        &target_serial,
        std::path::Path::new(&file_path),
        allow_downgrade.unwrap_or(false),
        &supported_abis,
        low_space_warning,
        None,
        Some(on_progress),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn fetch_app_hub_catalog(state: State<'_, AppState>) -> Result<AppHubCatalog, IpcError> {
    apps::fetch_app_hub_catalog(state.resource_dir.as_deref()).map_err(IpcError::from)
}

#[tauri::command]
async fn check_app_hub_updates(
    state: State<'_, AppState>,
    serial: Option<String>,
    app_ids: Option<Vec<String>>,
) -> Result<Vec<AppHubReleaseInfo>, IpcError> {
    let supported_abis = match state.resolve_target_serial(serial) {
        Ok(target_serial) => match state.adb_runner() {
            Ok(runner) => {
                fetch_device_install_context(&runner, &target_serial)
                    .await
                    .0
            }
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    apps::check_app_hub_updates(
        state.resource_dir.as_deref(),
        &supported_abis,
        app_ids.as_deref(),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn download_and_install_app(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
    app_id: String,
    asset_url: String,
    expected_sha256: Option<String>,
) -> Result<ApkInstallResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let (supported_abis, low_space_warning) =
        fetch_device_install_context(&runner, &target_serial).await;
    let temp_dir = state.app_data_dir.join("tmp-downloads");
    let on_progress = install_progress_callback(&app);
    apps::download_and_install_app(
        &runner,
        &target_serial,
        state.resource_dir.as_deref(),
        &app_id,
        &asset_url,
        expected_sha256.as_deref(),
        &temp_dir,
        &supported_abis,
        low_space_warning,
        Some(on_progress),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn get_animation_scales(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<AnimationScales, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    apps::get_animation_scales(&runner, &target_serial)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn set_animation_scales(
    state: State<'_, AppState>,
    serial: Option<String>,
    window_scale: f32,
    transition_scale: f32,
    animator_scale: f32,
) -> Result<AnimationScales, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    apps::set_animation_scales(
        &runner,
        &target_serial,
        AnimationScales {
            window_scale,
            transition_scale,
            animator_scale,
        },
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn trim_caches(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<TrimCachesResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    apps::trim_caches(&runner, &target_serial)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn get_debloat_catalog(state: State<'_, AppState>) -> Result<DebloatCatalog, IpcError> {
    debloat::load_debloat_catalog(state.resource_dir.as_deref()).map_err(IpcError::from)
}

#[tauri::command]
async fn create_debloat_backup(
    state: State<'_, AppState>,
    serial: Option<String>,
    label: Option<String>,
) -> Result<DebloatBackupMeta, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    debloat::create_debloat_backup(
        &runner,
        &target_serial,
        label.as_deref(),
        &state.backups_dir(),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn list_debloat_backups(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<Vec<DebloatBackupMeta>, IpcError> {
    let serial_filter = match serial {
        Some(s) => Some(validate_serial(&s)?),
        None => None,
    };
    debloat::list_debloat_backups(&state.backups_dir(), serial_filter.as_deref())
        .map_err(IpcError::from)
}

#[tauri::command]
async fn disable_packages(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
    package_names: Vec<String>,
    confirm_caution: Option<bool>,
) -> Result<PackageBatchResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let catalog = debloat::load_debloat_catalog(state.resource_dir.as_deref())?;
    let on_progress = debloat_progress_callback(&app);
    debloat::disable_packages(
        &runner,
        &target_serial,
        &package_names,
        confirm_caution.unwrap_or(false),
        &catalog,
        &state.backups_dir(),
        Some(on_progress),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn enable_packages(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
    package_names: Vec<String>,
) -> Result<PackageBatchResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let on_progress = debloat_progress_callback(&app);
    debloat::enable_packages(&runner, &target_serial, &package_names, Some(on_progress))
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn restore_debloat_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: Option<String>,
    backup_id: String,
) -> Result<PackageBatchResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    let on_progress = debloat_progress_callback(&app);
    debloat::restore_debloat_backup(
        &runner,
        &target_serial,
        &backup_id,
        &state.backups_dir(),
        Some(on_progress),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn list_launchers(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<Vec<LauncherApp>, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    customize::list_launchers(&runner, &target_serial)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn set_default_launcher(
    state: State<'_, AppState>,
    serial: Option<String>,
    package_name: String,
) -> Result<SetLauncherResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    customize::set_default_launcher(&runner, &target_serial, &package_name, &state.app_data_dir)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn restore_default_launcher(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<RestoreLauncherResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    customize::restore_default_launcher(&runner, &target_serial, &state.app_data_dir)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
async fn set_screensaver_or_wallpaper(
    state: State<'_, AppState>,
    serial: Option<String>,
    image_path: String,
    mode: WallpaperMode,
) -> Result<ApplyWallpaperResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    customize::set_screensaver_or_wallpaper(
        &runner,
        &target_serial,
        std::path::Path::new(&image_path),
        mode,
        None,
        None,
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn launch_deep_link(
    state: State<'_, AppState>,
    serial: Option<String>,
    uri: String,
    prefer_smarttube: Option<bool>,
) -> Result<LaunchDeepLinkResult, IpcError> {
    let target_serial = state.resolve_target_serial(serial)?;
    let runner = state.adb_runner()?;
    customize::launch_deep_link(
        &runner,
        &target_serial,
        &uri,
        prefer_smarttube.unwrap_or(false),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn export_diagnostic_report(
    state: State<'_, AppState>,
    serial: Option<String>,
    output_path: String,
) -> Result<ExportDiagnosticResult, IpcError> {
    let active_conn = state.get_active().ok().flatten();
    let target_serial = match serial {
        Some(s) => Some(validate_serial(&s)?),
        None => active_conn.as_ref().map(|c| c.serial.clone()),
    };
    let runner = state.adb_runner().ok();
    let adb_info = adb::probe_adb_info(state.resource_dir.as_deref())
        .await
        .ok();
    customize::export_diagnostic_report(
        runner.as_ref(),
        target_serial.as_deref(),
        adb_info.as_ref(),
        active_conn.as_ref(),
        std::path::Path::new(&output_path),
    )
    .await
    .map_err(IpcError::from)
}

#[tauri::command]
async fn list_saved_devices(state: State<'_, AppState>) -> Result<Vec<SavedDevice>, IpcError> {
    state.devices_store.list().map_err(IpcError::from)
}

#[tauri::command]
async fn save_device(
    state: State<'_, AppState>,
    request: SaveDeviceRequest,
) -> Result<SavedDevice, IpcError> {
    state.devices_store.upsert(request).map_err(IpcError::from)
}

#[tauri::command]
async fn update_device_nickname(
    state: State<'_, AppState>,
    id: String,
    nickname: String,
) -> Result<SavedDevice, IpcError> {
    state
        .devices_store
        .update_nickname(&id, &nickname)
        .map_err(IpcError::from)
}

#[tauri::command]
async fn remove_saved_device(state: State<'_, AppState>, id: String) -> Result<bool, IpcError> {
    state.devices_store.remove(&id).map_err(IpcError::from)
}

#[tauri::command]
async fn reconnect_saved_device(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<ConnectResult, IpcError> {
    let saved = state.devices_store.get(&id)?.ok_or_else(|| {
        IpcError::new(
            ErrorCode::StorageError,
            format!("Saved device '{id}' not found."),
            None,
            true,
        )
    })?;

    perform_connect(
        &app,
        &state,
        ConnectRequest {
            host: saved.host,
            port: saved.port,
            mode: saved.last_mode,
            set_active: Some(true),
        },
    )
    .await
}

pub fn desktop_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let resource_dir = app.path().resource_dir().ok();
            app.manage(AppState::new(app_data_dir, resource_dir));
            Ok(())
        })
}

pub fn desktop_commands() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync {
    tauri::generate_handler![
        get_adb_status,
        scan_network,
        discover_mdns,
        discover_all,
        pair_device,
        connect_device,
        disconnect_device,
        list_adb_devices,
        get_active_device,
        set_active_device,
        get_device_telemetry,
        list_saved_devices,
        save_device,
        update_device_nickname,
        remove_saved_device,
        reconnect_saved_device,
        start_screen_preview,
        stop_screen_preview,
        take_screenshot,
        send_key_event,
        send_text_input,
        send_tap,
        send_swipe,
        list_installed_packages,
        inspect_local_apk,
        install_local_apk,
        fetch_app_hub_catalog,
        check_app_hub_updates,
        download_and_install_app,
        get_animation_scales,
        set_animation_scales,
        trim_caches,
        get_debloat_catalog,
        create_debloat_backup,
        list_debloat_backups,
        disable_packages,
        enable_packages,
        restore_debloat_backup,
        list_launchers,
        set_default_launcher,
        restore_default_launcher,
        set_screensaver_or_wallpaper,
        launch_deep_link,
        export_diagnostic_report,
    ]
}

pub fn desktop_context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    desktop_builder()
        .invoke_handler(desktop_commands())
        .run(desktop_context())
        .expect("error while running TV Studio");
}
