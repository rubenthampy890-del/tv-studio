use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::adb::{validate_serial, AdbRunner};
use crate::telemetry::parse_df_k;

use super::AppsError;

const OPTIMIZER_TIMEOUT: Duration = Duration::from_secs(12);
const TRIM_CACHES_TIMEOUT: Duration = Duration::from_secs(30);

pub const MIN_ANIMATION_SCALE: f32 = 0.0;
pub const MAX_ANIMATION_SCALE: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationScales {
    pub window_scale: f32,
    pub transition_scale: f32,
    pub animator_scale: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimCachesResult {
    pub trimmed: bool,
    pub available_before_bytes: u64,
    pub available_after_bytes: u64,
    pub freed_bytes: i64,
}

/// Validates an Android global animation scale (`0.0..=2.0`, finite).
pub fn validate_animation_scale(scale: f32, label: &str) -> Result<f32, AppsError> {
    if !scale.is_finite() {
        return Err(AppsError::InvalidInput(format!(
            "Animation scale '{label}' must be a finite number."
        )));
    }
    if !(MIN_ANIMATION_SCALE..=MAX_ANIMATION_SCALE).contains(&scale) {
        return Err(AppsError::InvalidInput(format!(
            "Animation scale '{label}' must be between {MIN_ANIMATION_SCALE} and {MAX_ANIMATION_SCALE}."
        )));
    }
    // Round to 2 decimals for clean settings writes.
    Ok((scale * 100.0).round() / 100.0)
}

/// Parses `settings get global <key>` output (treats `null` / empty as `1.0`).
pub fn parse_scale_value(output: &str) -> f32 {
    let trimmed = output.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return 1.0;
    }
    trimmed
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(1.0)
}

/// Reads the three Android TV system animation scale settings in parallel.
pub async fn get_animation_scales(
    runner: &AdbRunner,
    serial: &str,
) -> Result<AnimationScales, AppsError> {
    let clean_serial = validate_serial(serial)?;

    let (win_res, trans_res, anim_res) = tokio::join!(
        runner.shell(
            &clean_serial,
            &["settings", "get", "global", "window_animation_scale"],
            OPTIMIZER_TIMEOUT,
        ),
        runner.shell(
            &clean_serial,
            &["settings", "get", "global", "transition_animation_scale"],
            OPTIMIZER_TIMEOUT,
        ),
        runner.shell(
            &clean_serial,
            &["settings", "get", "global", "animator_duration_scale"],
            OPTIMIZER_TIMEOUT,
        ),
    );

    Ok(AnimationScales {
        window_scale: parse_scale_value(&win_res?.stdout),
        transition_scale: parse_scale_value(&trans_res?.stdout),
        animator_scale: parse_scale_value(&anim_res?.stdout),
    })
}

/// Applies validated global animation scale settings (`0.0..=2.0`).
pub async fn set_animation_scales(
    runner: &AdbRunner,
    serial: &str,
    scales: AnimationScales,
) -> Result<AnimationScales, AppsError> {
    let clean_serial = validate_serial(serial)?;
    let window_scale = validate_animation_scale(scales.window_scale, "windowScale")?;
    let transition_scale = validate_animation_scale(scales.transition_scale, "transitionScale")?;
    let animator_scale = validate_animation_scale(scales.animator_scale, "animatorScale")?;

    let w_str = format!("{window_scale:.2}");
    let t_str = format!("{transition_scale:.2}");
    let a_str = format!("{animator_scale:.2}");

    runner
        .shell(
            &clean_serial,
            &[
                "settings",
                "put",
                "global",
                "window_animation_scale",
                &w_str,
            ],
            OPTIMIZER_TIMEOUT,
        )
        .await?;
    runner
        .shell(
            &clean_serial,
            &[
                "settings",
                "put",
                "global",
                "transition_animation_scale",
                &t_str,
            ],
            OPTIMIZER_TIMEOUT,
        )
        .await?;
    runner
        .shell(
            &clean_serial,
            &[
                "settings",
                "put",
                "global",
                "animator_duration_scale",
                &a_str,
            ],
            OPTIMIZER_TIMEOUT,
        )
        .await?;

    Ok(AnimationScales {
        window_scale,
        transition_scale,
        animator_scale,
    })
}

/// Runs `pm trim-caches 999G` and reports `/data` free-space delta.
pub async fn trim_caches(runner: &AdbRunner, serial: &str) -> Result<TrimCachesResult, AppsError> {
    let clean_serial = validate_serial(serial)?;

    let before_out = runner
        .shell(&clean_serial, &["df", "-k", "/data"], OPTIMIZER_TIMEOUT)
        .await?;
    let available_before_bytes = parse_df_k(&before_out.stdout, "/data")
        .map(|s| s.available_bytes)
        .unwrap_or(0);

    let trim_out = runner
        .shell_allow_nonzero(
            &clean_serial,
            &["pm", "trim-caches", "999G"],
            TRIM_CACHES_TIMEOUT,
        )
        .await?;
    let trimmed = trim_out.exit_code == 0;

    let after_out = runner
        .shell(&clean_serial, &["df", "-k", "/data"], OPTIMIZER_TIMEOUT)
        .await?;
    let available_after_bytes = parse_df_k(&after_out.stdout, "/data")
        .map(|s| s.available_bytes)
        .unwrap_or(available_before_bytes);

    let freed_diff = i128::from(available_after_bytes) - i128::from(available_before_bytes);
    let freed_bytes = freed_diff.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;

    Ok(TrimCachesResult {
        trimmed,
        available_before_bytes,
        available_after_bytes,
        freed_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_animation_scale_bounds() {
        assert_eq!(validate_animation_scale(0.0, "w").unwrap(), 0.0);
        assert_eq!(validate_animation_scale(0.5, "w").unwrap(), 0.5);
        assert_eq!(validate_animation_scale(1.0, "w").unwrap(), 1.0);
        assert_eq!(validate_animation_scale(2.0, "w").unwrap(), 2.0);
        assert_eq!(validate_animation_scale(0.555, "w").unwrap(), 0.56);

        assert!(validate_animation_scale(-0.1, "w").is_err());
        assert!(validate_animation_scale(2.1, "w").is_err());
        assert!(validate_animation_scale(f32::NAN, "w").is_err());
        assert!(validate_animation_scale(f32::INFINITY, "w").is_err());
    }

    #[test]
    fn parses_settings_scale_values() {
        assert_eq!(parse_scale_value("0.5\n"), 0.5);
        assert_eq!(parse_scale_value("null\n"), 1.0);
        assert_eq!(parse_scale_value(""), 1.0);
        assert_eq!(parse_scale_value("-1.0"), 1.0);
        assert_eq!(parse_scale_value("0"), 0.0);
    }
}
