use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const LOW_SPACE_THRESHOLD_BYTES: u64 = 500 * 1024 * 1024; // 500 MiB
pub const LOW_SPACE_THRESHOLD_PERCENT: f32 = 90.0;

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

/// Parses `getprop` output lines formatted as `[key]: [value]`.
pub fn parse_getprop_map(output: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();

    for raw_line in output.lines() {
        let line = raw_line.trim();
        let Some(rest) = line.strip_prefix('[') else {
            continue;
        };
        let Some((key, after_key)) = rest.split_once("]: [") else {
            continue;
        };
        let Some(val) = after_key.strip_suffix(']') else {
            continue;
        };
        if !key.is_empty() {
            map.insert(key.to_string(), val.trim().to_string());
        }
    }

    map
}

fn non_empty_prop(map: &BTreeMap<String, String>, key: &str) -> Option<String> {
    map.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Extracts structured device metadata (`DeviceProps`) from raw `getprop` output.
pub fn parse_device_props(getprop_output: &str) -> DeviceProps {
    let map = parse_getprop_map(getprop_output);

    let model = non_empty_prop(&map, "ro.product.model")
        .or_else(|| non_empty_prop(&map, "ro.product.vendor.model"))
        .unwrap_or_else(|| "Unknown Android TV".to_string());
    let manufacturer = non_empty_prop(&map, "ro.product.manufacturer")
        .or_else(|| non_empty_prop(&map, "ro.product.vendor.manufacturer"))
        .unwrap_or_else(|| "Unknown".to_string());
    let brand = non_empty_prop(&map, "ro.product.brand")
        .or_else(|| non_empty_prop(&map, "ro.product.vendor.brand"))
        .unwrap_or_else(|| "Unknown".to_string());
    let device = non_empty_prop(&map, "ro.product.device")
        .or_else(|| non_empty_prop(&map, "ro.product.name"))
        .unwrap_or_else(|| "unknown".to_string());
    let android_release =
        non_empty_prop(&map, "ro.build.version.release").unwrap_or_else(|| "unknown".to_string());
    let sdk_int = non_empty_prop(&map, "ro.build.version.sdk")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);

    let mut supported_abis: Vec<String> = non_empty_prop(&map, "ro.product.cpu.abilist")
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let primary_abi = non_empty_prop(&map, "ro.product.cpu.abi")
        .or_else(|| supported_abis.first().cloned())
        .unwrap_or_else(|| "unknown".to_string());

    if supported_abis.is_empty() && primary_abi != "unknown" {
        supported_abis.push(primary_abi.clone());
    }

    let security_patch = non_empty_prop(&map, "ro.build.version.security_patch");
    let build_display = non_empty_prop(&map, "ro.build.display.id");

    DeviceProps {
        model,
        manufacturer,
        brand,
        device,
        android_release,
        sdk_int,
        primary_abi,
        supported_abis,
        security_patch,
        build_display,
    }
}

/// Parses a single `/proc/meminfo` kB value into bytes.
fn parse_meminfo_kb(value_part: &str) -> Option<u64> {
    let number = value_part.split_whitespace().next()?;
    let kb = number.parse::<u64>().ok()?;
    kb.checked_mul(1024)
}

/// Parses `/proc/meminfo` output into `MemoryInfo` with byte counts and rounded usage percentage.
pub fn parse_meminfo(output: &str) -> Result<MemoryInfo, String> {
    let mut mem_total: Option<u64> = None;
    let mut mem_available: Option<u64> = None;
    let mut mem_free: Option<u64> = None;
    let mut buffers: Option<u64> = None;
    let mut cached: Option<u64> = None;
    let mut swap_total: Option<u64> = None;
    let mut swap_free: Option<u64> = None;

    for line in output.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(bytes) = parse_meminfo_kb(rest.trim()) else {
            continue;
        };
        match key.trim() {
            "MemTotal" => mem_total = Some(bytes),
            "MemAvailable" => mem_available = Some(bytes),
            "MemFree" => mem_free = Some(bytes),
            "Buffers" => buffers = Some(bytes),
            "Cached" => cached = Some(bytes),
            "SwapTotal" => swap_total = Some(bytes),
            "SwapFree" => swap_free = Some(bytes),
            _ => {}
        }
    }

    let ram_total_bytes =
        mem_total.ok_or_else(|| "Missing MemTotal in /proc/meminfo output.".to_string())?;
    let ram_available_bytes = mem_available
        .unwrap_or_else(|| {
            mem_free
                .unwrap_or(0)
                .saturating_add(buffers.unwrap_or(0))
                .saturating_add(cached.unwrap_or(0))
        })
        .min(ram_total_bytes);
    let ram_used_bytes = ram_total_bytes.saturating_sub(ram_available_bytes);
    let ram_used_percent = if ram_total_bytes == 0 {
        0.0
    } else {
        round_one_decimal((ram_used_bytes as f64 / ram_total_bytes as f64 * 100.0) as f32)
    };

    let swap_total_bytes = swap_total.unwrap_or(0);
    let swap_free_bytes = swap_free.unwrap_or(0).min(swap_total_bytes);
    let swap_used_bytes = swap_total_bytes.saturating_sub(swap_free_bytes);

    Ok(MemoryInfo {
        ram_total_bytes,
        ram_available_bytes,
        ram_used_bytes,
        ram_used_percent,
        swap_total_bytes,
        swap_free_bytes,
        swap_used_bytes,
    })
}

fn round_one_decimal(value: f32) -> f32 {
    (value.clamp(0.0, 100.0) * 10.0).round() / 10.0
}

/// Parses `df -k <mount_point>` output (supports both single-line and wrapped two-line formats).
pub fn parse_df_k(output: &str, default_mount_point: &str) -> Result<StorageInfo, String> {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return Err("Empty df -k output.".to_string());
    }

    // Collect data tokens, joining wrapped lines when a filesystem path occupies its own line.
    let mut rows: Vec<Vec<&str>> = Vec::new();
    let mut pending_fs: Option<&str> = None;

    for line in lines {
        if line.starts_with("Filesystem") {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() == 1 {
            pending_fs = Some(tokens[0]);
            continue;
        }
        if let Some(fs) = pending_fs.take() {
            let mut combined = Vec::with_capacity(tokens.len() + 1);
            combined.push(fs);
            combined.extend(tokens);
            rows.push(combined);
        } else {
            rows.push(tokens);
        }
    }

    let row = rows
        .iter()
        .find(|r| r.len() >= 5 && r.last().copied() == Some(default_mount_point))
        .or_else(|| rows.iter().find(|r| r.len() >= 4))
        .ok_or_else(|| "Could not locate storage row in df -k output.".to_string())?;

    let total_kb: u64 = row[1]
        .parse()
        .map_err(|_| format!("Invalid df total KiB value '{}'.", row[1]))?;
    let used_kb: u64 = row[2]
        .parse()
        .map_err(|_| format!("Invalid df used KiB value '{}'.", row[2]))?;
    let avail_kb: u64 = row[3]
        .parse()
        .map_err(|_| format!("Invalid df available KiB value '{}'.", row[3]))?;

    let total_bytes = total_kb.saturating_mul(1024);
    let used_bytes = used_kb.saturating_mul(1024);
    let available_bytes = avail_kb.saturating_mul(1024);
    let used_percent = if total_bytes == 0 {
        0.0
    } else {
        round_one_decimal((used_bytes as f64 / total_bytes as f64 * 100.0) as f32)
    };

    let mount_point = row
        .get(5)
        .copied()
        .unwrap_or(default_mount_point)
        .to_string();

    let low_space_warning =
        available_bytes < LOW_SPACE_THRESHOLD_BYTES || used_percent >= LOW_SPACE_THRESHOLD_PERCENT;

    Ok(StorageInfo {
        mount_point,
        total_bytes,
        used_bytes,
        available_bytes,
        used_percent,
        low_space_warning,
    })
}

fn parse_dimensions(text: &str) -> Option<(u32, u32)> {
    let (w_str, h_str) = text.trim().split_once('x')?;
    let w = w_str.trim().parse::<u32>().ok()?;
    let h = h_str.trim().parse::<u32>().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

/// Parses `wm size` output into `(physical_w, physical_h, override_w, override_h)`.
pub fn parse_wm_size(output: &str) -> Option<(u32, u32, Option<u32>, Option<u32>)> {
    let mut physical: Option<(u32, u32)> = None;
    let mut override_sz: Option<(u32, u32)> = None;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("Physical size:") {
            physical = parse_dimensions(rest);
        } else if let Some(rest) = line.strip_prefix("Override size:") {
            override_sz = parse_dimensions(rest);
        }
    }

    let (w, h) = physical.or(override_sz)?;
    let (ow, oh) = match override_sz {
        Some((ow, oh)) => (Some(ow), Some(oh)),
        None => (None, None),
    };
    Some((w, h, ow, oh))
}

/// Parses `wm density` output, preferring `Override density` when present.
pub fn parse_wm_density(output: &str) -> Option<u32> {
    let mut physical = None;
    let mut override_dpi = None;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("Physical density:") {
            physical = rest.trim().parse::<u32>().ok();
        } else if let Some(rest) = line.strip_prefix("Override density:") {
            override_dpi = rest.trim().parse::<u32>().ok();
        }
    }

    override_dpi.or(physical)
}

/// Combines `wm size` and optional `wm density` outputs into `DisplayInfo`.
pub fn parse_display_info(
    wm_size_output: &str,
    wm_density_output: Option<&str>,
) -> Option<DisplayInfo> {
    let (width_px, height_px, override_width_px, override_height_px) =
        parse_wm_size(wm_size_output)?;
    let density_dpi = wm_density_output.and_then(parse_wm_density);

    Some(DisplayInfo {
        width_px,
        height_px,
        override_width_px,
        override_height_px,
        density_dpi,
    })
}

/// Splits single-round-trip batched `adb shell` output into sections keyed by exact delimiter lines.
///
/// Only exact full-line matches against the caller's known marker list advance the active section
/// (first occurrence wins per marker so spoofed duplicate lines inside prior output cannot overwrite
/// earlier sections).
pub fn parse_batched_sections(output: &str, markers: &[&str]) -> BTreeMap<String, String> {
    let mut sections: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<&str> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(marker) = markers.iter().copied().find(|m| *m == trimmed) {
            if sections.contains_key(marker) {
                // Ignore duplicate/spoofed marker lines once a section has been opened.
                current = None;
                continue;
            }
            sections.insert(marker.to_string(), String::new());
            current = Some(marker);
            continue;
        }
        if let Some(active) = current {
            if let Some(buf) = sections.get_mut(active) {
                buf.push_str(line);
                buf.push('\n');
            }
        }
    }

    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_batched_sections_and_ignores_spoofed_duplicates() {
        let m1 = "===SEC_A===";
        let m2 = "===SEC_B===";
        let raw = "\
===SEC_A===
MemTotal: 1000 kB
===SEC_B===
/dev/data 100 50 50 50% /data
===SEC_A===
SPOOFED
";
        let sections = parse_batched_sections(raw, &[m1, m2]);
        assert_eq!(sections.get(m1).unwrap().trim(), "MemTotal: 1000 kB");
        assert_eq!(
            sections.get(m2).unwrap().trim(),
            "/dev/data 100 50 50 50% /data"
        );
    }

    #[test]
    fn parses_getprop_into_device_props() {
        let sample = "\
[ro.product.model]: [Chromecast]
[ro.product.manufacturer]: [Google]
[ro.product.brand]: [google]
[ro.product.device]: [sabrina]
[ro.build.version.release]: [12]
[ro.build.version.sdk]: [31]
[ro.product.cpu.abi]: [armeabi-v7a]
[ro.product.cpu.abilist]: [armeabi-v7a,armeabi]
[ro.build.version.security_patch]: [2024-09-01]
[ro.build.display.id]: [STTL.240812.006]
";
        let props = parse_device_props(sample);
        assert_eq!(props.model, "Chromecast");
        assert_eq!(props.manufacturer, "Google");
        assert_eq!(props.brand, "google");
        assert_eq!(props.device, "sabrina");
        assert_eq!(props.android_release, "12");
        assert_eq!(props.sdk_int, 31);
        assert_eq!(props.primary_abi, "armeabi-v7a");
        assert_eq!(props.supported_abis, vec!["armeabi-v7a", "armeabi"]);
        assert_eq!(props.security_patch.as_deref(), Some("2024-09-01"));
        assert_eq!(props.build_display.as_deref(), Some("STTL.240812.006"));
    }

    #[test]
    fn parses_getprop_with_missing_fields_safely() {
        let props = parse_device_props("[ro.product.model]: [Shield Android TV]\n");
        assert_eq!(props.model, "Shield Android TV");
        assert_eq!(props.manufacturer, "Unknown");
        assert_eq!(props.sdk_int, 0);
        assert_eq!(props.primary_abi, "unknown");
        assert!(props.supported_abis.is_empty());
        assert!(props.security_patch.is_none());
    }

    #[test]
    fn parses_meminfo_with_memavailable() {
        let sample = "\
MemTotal:        2048000 kB
MemFree:          200000 kB
MemAvailable:    1024000 kB
Buffers:           50000 kB
Cached:           400000 kB
SwapTotal:        512000 kB
SwapFree:         256000 kB
";
        let mem = parse_meminfo(sample).unwrap();
        assert_eq!(mem.ram_total_bytes, 2_048_000 * 1024);
        assert_eq!(mem.ram_available_bytes, 1_024_000 * 1024);
        assert_eq!(mem.ram_used_bytes, 1_024_000 * 1024);
        assert_eq!(mem.ram_used_percent, 50.0);
        assert_eq!(mem.swap_total_bytes, 512_000 * 1024);
        assert_eq!(mem.swap_free_bytes, 256_000 * 1024);
        assert_eq!(mem.swap_used_bytes, 256_000 * 1024);
    }

    #[test]
    fn parses_meminfo_fallback_without_memavailable() {
        let sample = "\
MemTotal:        1000000 kB
MemFree:          100000 kB
Buffers:           50000 kB
Cached:           250000 kB
";
        let mem = parse_meminfo(sample).unwrap();
        assert_eq!(mem.ram_available_bytes, 400_000 * 1024);
        assert_eq!(mem.ram_used_bytes, 600_000 * 1024);
        assert_eq!(mem.ram_used_percent, 60.0);
        assert_eq!(mem.swap_total_bytes, 0);
    }

    #[test]
    fn parses_df_k_single_and_wrapped_lines() {
        let single = "\
Filesystem      1K-blocks    Used Available Use% Mounted on
/dev/block/dm-5   4600000 3000000   1600000  65% /data
";
        let info = parse_df_k(single, "/data").unwrap();
        assert_eq!(info.mount_point, "/data");
        assert_eq!(info.total_bytes, 4_600_000 * 1024);
        assert_eq!(info.used_bytes, 3_000_000 * 1024);
        assert_eq!(info.available_bytes, 1_600_000 * 1024);
        assert_eq!(info.used_percent, 65.2);
        assert!(!info.low_space_warning);

        let wrapped = "\
Filesystem            1K-blocks    Used Available Use% Mounted on
/dev/block/mmcblk0p28
                        4000000 3700000    300000  93% /data
";
        let low = parse_df_k(wrapped, "/data").unwrap();
        assert_eq!(low.mount_point, "/data");
        assert_eq!(low.available_bytes, 300_000 * 1024);
        assert!(low.low_space_warning);
    }

    #[test]
    fn sets_low_space_warning_by_threshold_rules() {
        // Above 500 MiB free, but >= 90% used -> warning true
        let high_pct = "\
Filesystem 1K-blocks Used Available Use% Mounted on
/dev/data  10000000 9050000 950000 91% /data
";
        assert!(parse_df_k(high_pct, "/data").unwrap().low_space_warning);

        // Under 90% used, but < 500 MiB free -> warning true
        let low_abs = "\
Filesystem 1K-blocks Used Available Use% Mounted on
/dev/data  2000000 1600000 400000 80% /data
";
        assert!(parse_df_k(low_abs, "/data").unwrap().low_space_warning);
    }

    #[test]
    fn parses_wm_size_and_density() {
        let size = "Physical size: 1920x1080\nOverride size: 1280x720\n";
        let density = "Physical density: 320\nOverride density: 240\n";
        let display = parse_display_info(size, Some(density)).unwrap();
        assert_eq!(display.width_px, 1920);
        assert_eq!(display.height_px, 1080);
        assert_eq!(display.override_width_px, Some(1280));
        assert_eq!(display.override_height_px, Some(720));
        assert_eq!(display.density_dpi, Some(240));

        let simple = parse_display_info("Physical size: 3840x2160\n", None).unwrap();
        assert_eq!(simple.width_px, 3840);
        assert_eq!(simple.height_px, 2160);
        assert_eq!(simple.override_width_px, None);
        assert_eq!(simple.density_dpi, None);
    }
}
