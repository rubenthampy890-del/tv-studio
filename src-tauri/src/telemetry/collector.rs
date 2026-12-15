use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use thiserror::Error;

use crate::adb::{validate_serial, AdbError, AdbRunner};

use super::parser::{
    parse_batched_sections, parse_device_props, parse_df_k, parse_display_info, parse_meminfo,
    DeviceProps, DeviceTelemetry, DisplayInfo,
};

const TELEMETRY_CMD_TIMEOUT: Duration = Duration::from_secs(10);

// Static constant delimiters (never derived from user input) used to split single-round-trip
// `adb shell` telemetry batches.
pub const MARKER_MEMINFO: &str = "===TVSTUDIO_SEC_MEMINFO_8F3A===";
pub const MARKER_DF: &str = "===TVSTUDIO_SEC_DF_8F3A===";
pub const MARKER_GETPROP: &str = "===TVSTUDIO_SEC_GETPROP_8F3A===";
pub const MARKER_WM_SIZE: &str = "===TVSTUDIO_SEC_WMSIZE_8F3A===";
pub const MARKER_WM_DENSITY: &str = "===TVSTUDIO_SEC_WMDENSITY_8F3A===";

/// Fixed, non-interpolated script that reads dynamic RAM/storage in a single ADB shell RTT.
const BATCH_DYNAMIC_SCRIPT: &str = "echo ===TVSTUDIO_SEC_MEMINFO_8F3A===; cat /proc/meminfo; echo ===TVSTUDIO_SEC_DF_8F3A===; df -k /data";

/// Fixed, non-interpolated script that reads static device identity + dynamic telemetry in one RTT.
const BATCH_FULL_SCRIPT: &str = "echo ===TVSTUDIO_SEC_GETPROP_8F3A===; getprop; echo ===TVSTUDIO_SEC_MEMINFO_8F3A===; cat /proc/meminfo; echo ===TVSTUDIO_SEC_DF_8F3A===; df -k /data; echo ===TVSTUDIO_SEC_WMSIZE_8F3A===; wm size 2>/dev/null || true; echo ===TVSTUDIO_SEC_WMDENSITY_8F3A===; wm density 2>/dev/null || true";

#[derive(Debug, Clone)]
struct StaticTelemetryCacheEntry {
    props: DeviceProps,
    display: Option<DisplayInfo>,
}

fn static_cache() -> &'static Mutex<HashMap<String, StaticTelemetryCacheEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<String, StaticTelemetryCacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn get_cached_static(serial: &str) -> Option<StaticTelemetryCacheEntry> {
    static_cache()
        .lock()
        .ok()
        .and_then(|map| map.get(serial).cloned())
}

fn set_cached_static(serial: String, entry: StaticTelemetryCacheEntry) {
    if let Ok(mut map) = static_cache().lock() {
        // Bound cache size cleanly in case a user switches across many endpoints.
        if map.len() >= 32 && !map.contains_key(&serial) {
            map.clear();
        }
        map.insert(serial, entry);
    }
}

/// Invalidates cached static `DeviceProps`/`DisplayInfo` for `serial` (or all devices when `None`).
pub fn invalidate_telemetry_cache(serial: Option<&str>) {
    if let Ok(mut map) = static_cache().lock() {
        match serial {
            Some(s) => {
                map.remove(s);
            }
            None => map.clear(),
        }
    }
}

#[derive(Debug, Error)]
pub enum TelemetryError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    Parse(String),
}

/// Collects a `DeviceTelemetry` snapshot using a single batched `adb shell` round-trip.
/// Static `DeviceProps` and `DisplayInfo` are cached per `serial`, so recurring 2s polls
/// only read `/proc/meminfo` and `df -k /data` (cutting Wi-Fi ADB overhead by ~80%).
pub async fn collect_telemetry(
    runner: &AdbRunner,
    serial: &str,
) -> Result<DeviceTelemetry, TelemetryError> {
    let clean_serial = validate_serial(serial)?;

    let (props, display, meminfo_raw, df_raw) =
        if let Some(cached) = get_cached_static(&clean_serial) {
            let out = runner
                .shell(
                    &clean_serial,
                    &[BATCH_DYNAMIC_SCRIPT],
                    TELEMETRY_CMD_TIMEOUT,
                )
                .await?;
            let sections = parse_batched_sections(&out.stdout, &[MARKER_MEMINFO, MARKER_DF]);
            let meminfo = sections.get(MARKER_MEMINFO).cloned().unwrap_or_default();
            let df = sections.get(MARKER_DF).cloned().unwrap_or_default();
            (cached.props, cached.display, meminfo, df)
        } else {
            let out = runner
                .shell(&clean_serial, &[BATCH_FULL_SCRIPT], TELEMETRY_CMD_TIMEOUT)
                .await?;
            let sections = parse_batched_sections(
                &out.stdout,
                &[
                    MARKER_GETPROP,
                    MARKER_MEMINFO,
                    MARKER_DF,
                    MARKER_WM_SIZE,
                    MARKER_WM_DENSITY,
                ],
            );

            let getprop_raw = sections
                .get(MARKER_GETPROP)
                .map(String::as_str)
                .unwrap_or_default();
            if getprop_raw.trim().is_empty() {
                return Err(TelemetryError::Parse(
                    "Device returned empty getprop output.".to_string(),
                ));
            }

            let props = parse_device_props(getprop_raw);
            let wm_size_raw = sections
                .get(MARKER_WM_SIZE)
                .map(String::as_str)
                .unwrap_or_default();
            let wm_density_raw = sections
                .get(MARKER_WM_DENSITY)
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty());
            let display = parse_display_info(wm_size_raw, wm_density_raw);

            set_cached_static(
                clean_serial.clone(),
                StaticTelemetryCacheEntry {
                    props: props.clone(),
                    display: display.clone(),
                },
            );

            let meminfo = sections.get(MARKER_MEMINFO).cloned().unwrap_or_default();
            let df = sections.get(MARKER_DF).cloned().unwrap_or_default();
            (props, display, meminfo, df)
        };

    let memory = parse_meminfo(&meminfo_raw).map_err(TelemetryError::Parse)?;
    let storage = parse_df_k(&df_raw, "/data").map_err(TelemetryError::Parse)?;
    let collected_at_iso = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);

    Ok(DeviceTelemetry {
        serial: clean_serial,
        props,
        memory,
        storage,
        display,
        collected_at_iso,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_and_invalidates_static_telemetry_per_serial() {
        let key_a = "test-cache-a:5555".to_string();
        let key_b = "test-cache-b:5555".to_string();
        let entry = StaticTelemetryCacheEntry {
            props: parse_device_props("[ro.product.model]: [Mock TV]\n"),
            display: parse_display_info("Physical size: 1920x1080\n", None),
        };

        set_cached_static(key_a.clone(), entry.clone());
        set_cached_static(key_b.clone(), entry);
        assert!(get_cached_static(&key_a).is_some());
        assert!(get_cached_static(&key_b).is_some());

        invalidate_telemetry_cache(Some(&key_a));
        assert!(get_cached_static(&key_a).is_none());
        assert!(get_cached_static(&key_b).is_some());

        invalidate_telemetry_cache(Some(&key_b));
        assert!(get_cached_static(&key_b).is_none());
    }
}
