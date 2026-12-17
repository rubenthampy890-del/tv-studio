use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use uuid::Uuid;

use crate::adb::{validate_serial, AdbRunner};

use super::backup::{create_debloat_backup, load_debloat_backup};
use super::catalog::{DebloatCatalog, RiskLevel};
use super::{
    validate_package_name, DebloatError, DebloatProgressCallback, DebloatProgressEvent,
    PackageBatchResult, PackageFailure,
};

const PM_MUTATION_TIMEOUT: Duration = Duration::from_secs(15);

/// Hard defense-in-depth floor of critical Android TV packages that may NEVER be disabled
/// even if a custom/stale catalog omits them.
const ALWAYS_PROTECTED_PACKAGES: &[&str] = &[
    "android",
    "com.android.systemui",
    "com.android.settings",
    "com.android.tv.settings",
    "com.android.packageinstaller",
    "com.google.android.packageinstaller",
    "com.android.providers.settings",
    "com.android.providers.tv",
    "com.android.shell",
    "com.android.inputmethod.latin",
    "com.google.android.inputmethod.latin",
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.android.vending",
    "com.google.android.tvlauncher",
    "com.google.android.apps.tv.launcherx",
];

/// Validates package names, unconditionally rejects `protected` packages, and enforces
/// `confirm_caution` whenever any requested package is marked `caution`.
pub fn evaluate_disable_guardrails(
    package_names: &[String],
    catalog: &DebloatCatalog,
    confirm_caution: bool,
) -> Result<Vec<String>, DebloatError> {
    if package_names.is_empty() {
        return Err(DebloatError::InvalidInput(
            "Select at least one package to disable.".to_string(),
        ));
    }

    let mut seen = HashSet::new();
    let mut clean_packages = Vec::with_capacity(package_names.len());
    let mut protected_hits = Vec::new();
    let mut caution_hits = Vec::new();

    for raw in package_names {
        let clean = validate_package_name(raw)?;
        if !seen.insert(clean.clone()) {
            continue;
        }

        let catalog_risk = catalog.risk_of(&clean);
        let is_hard_protected = ALWAYS_PROTECTED_PACKAGES.contains(&clean.as_str());

        if is_hard_protected || catalog_risk == Some(RiskLevel::Protected) {
            protected_hits.push(clean);
            continue;
        }

        if catalog_risk == Some(RiskLevel::Caution) {
            caution_hits.push(clean.clone());
        }

        clean_packages.push(clean);
    }

    if !protected_hits.is_empty() {
        return Err(DebloatError::ProtectedPackage(format!(
            "Refusing to disable protected system package(s): {}. These are locked to prevent boot loops or losing TV access.",
            protected_hits.join(", ")
        )));
    }

    if !caution_hits.is_empty() && !confirm_caution {
        return Err(DebloatError::CautionConfirmationRequired(format!(
            "Caution confirmation required before disabling: {}.",
            caution_hits.join(", ")
        )));
    }

    Ok(clean_packages)
}

fn is_pm_mutation_ok(stdout: &str, stderr: &str) -> bool {
    let combined = format!("{stdout}\n{stderr}").to_ascii_lowercase();
    !combined.contains("exception")
        && !combined.contains("unknown package")
        && !combined.contains("error:")
}

/// Safely disables packages via `pm disable-user --user 0 <pkg>`.
/// Enforces protected/caution guardrails and ALWAYS creates a backup snapshot first.
pub async fn disable_packages(
    runner: &AdbRunner,
    serial: &str,
    package_names: &[String],
    confirm_caution: bool,
    catalog: &DebloatCatalog,
    backups_dir: &Path,
    on_progress: Option<DebloatProgressCallback>,
) -> Result<PackageBatchResult, DebloatError> {
    let clean_serial = validate_serial(serial)?;
    let targets = evaluate_disable_guardrails(package_names, catalog, confirm_caution)?;

    // Always capture an atomic recovery snapshot BEFORE modifying the device.
    let backup_meta = create_debloat_backup(
        runner,
        &clean_serial,
        Some("Auto Backup Before Debloat"),
        backups_dir,
    )
    .await?;

    let job_id = Uuid::new_v4().to_string();
    let total = targets.len();
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();

    for (idx, pkg) in targets.iter().enumerate() {
        match runner
            .shell(
                &clean_serial,
                &["pm", "disable-user", "--user", "0", pkg],
                PM_MUTATION_TIMEOUT,
            )
            .await
        {
            Ok(out) => {
                let combined = format!("{}\n{}", out.stdout, out.stderr).to_ascii_lowercase();
                if is_pm_mutation_ok(&out.stdout, &out.stderr)
                    && (combined.contains("new state: disabled")
                        || combined.contains("disabled-user")
                        || out.exit_code == 0)
                {
                    succeeded.push(pkg.clone());
                } else {
                    let msg = format!("{} {}", out.stdout.trim(), out.stderr.trim())
                        .trim()
                        .to_string();
                    failed.push(PackageFailure {
                        package_name: pkg.clone(),
                        message: msg,
                    });
                }
            }
            Err(err) => {
                failed.push(PackageFailure {
                    package_name: pkg.clone(),
                    message: err.to_string(),
                });
            }
        }

        if let Some(cb) = &on_progress {
            cb(DebloatProgressEvent {
                job_id: job_id.clone(),
                current_package: pkg.clone(),
                completed: idx + 1,
                total,
            });
        }
    }

    Ok(PackageBatchResult {
        succeeded,
        failed,
        backup_id: Some(backup_meta.id),
    })
}

/// Re-enables packages via `pm enable --user 0 <pkg>`.
pub async fn enable_packages(
    runner: &AdbRunner,
    serial: &str,
    package_names: &[String],
    on_progress: Option<DebloatProgressCallback>,
) -> Result<PackageBatchResult, DebloatError> {
    let clean_serial = validate_serial(serial)?;
    if package_names.is_empty() {
        return Err(DebloatError::InvalidInput(
            "Select at least one package to enable.".to_string(),
        ));
    }

    let mut seen = HashSet::new();
    let mut targets = Vec::with_capacity(package_names.len());
    for raw in package_names {
        let clean = validate_package_name(raw)?;
        if seen.insert(clean.clone()) {
            targets.push(clean);
        }
    }

    let job_id = Uuid::new_v4().to_string();
    let total = targets.len();
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();

    for (idx, pkg) in targets.iter().enumerate() {
        match runner
            .shell(
                &clean_serial,
                &["pm", "enable", "--user", "0", pkg],
                PM_MUTATION_TIMEOUT,
            )
            .await
        {
            Ok(out) => {
                if is_pm_mutation_ok(&out.stdout, &out.stderr) {
                    succeeded.push(pkg.clone());
                } else {
                    let msg = format!("{} {}", out.stdout.trim(), out.stderr.trim())
                        .trim()
                        .to_string();
                    failed.push(PackageFailure {
                        package_name: pkg.clone(),
                        message: msg,
                    });
                }
            }
            Err(err) => failed.push(PackageFailure {
                package_name: pkg.clone(),
                message: err.to_string(),
            }),
        }

        if let Some(cb) = &on_progress {
            cb(DebloatProgressEvent {
                job_id: job_id.clone(),
                current_package: pkg.clone(),
                completed: idx + 1,
                total,
            });
        }
    }

    Ok(PackageBatchResult {
        succeeded,
        failed,
        backup_id: None,
    })
}

/// Restores a saved backup snapshot by re-enabling every package recorded as enabled in it
/// that is currently disabled on the device (falls back to all snapshot-enabled packages if querying fails).
pub async fn restore_debloat_backup(
    runner: &AdbRunner,
    serial: &str,
    backup_id: &str,
    backups_dir: &Path,
    on_progress: Option<DebloatProgressCallback>,
) -> Result<PackageBatchResult, DebloatError> {
    let clean_serial = validate_serial(serial)?;
    let backup = load_debloat_backup(backups_dir, backup_id)?;

    let to_enable: Vec<String> = match runner
        .shell_allow_nonzero(
            &clean_serial,
            &["pm", "list", "packages", "-d"],
            PM_MUTATION_TIMEOUT,
        )
        .await
    {
        Ok(out) if out.exit_code == 0 => {
            let currently_disabled: HashSet<String> =
                super::backup::parse_pm_list_packages(&out.stdout)
                    .into_iter()
                    .collect();
            let diff: Vec<String> = backup
                .enabled_packages
                .iter()
                .filter(|pkg| currently_disabled.contains(*pkg))
                .cloned()
                .collect();
            if diff.is_empty() {
                return Ok(PackageBatchResult {
                    succeeded: Vec::new(),
                    failed: Vec::new(),
                    backup_id: Some(backup.id),
                });
            }
            diff
        }
        _ => backup.enabled_packages.clone(),
    };

    let mut result = enable_packages(runner, &clean_serial, &to_enable, on_progress).await?;
    result.backup_id = Some(backup.id);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::super::catalog::load_debloat_catalog;
    use super::*;

    #[test]
    fn unconditionally_refuses_protected_packages() {
        let catalog = load_debloat_catalog(None).unwrap();

        let err = evaluate_disable_guardrails(
            &["com.google.android.feedback".into(), "android".into()],
            &catalog,
            true,
        )
        .unwrap_err();
        assert!(matches!(err, DebloatError::ProtectedPackage(_)));

        let err_launcher = evaluate_disable_guardrails(
            &["com.google.android.apps.tv.launcherx".into()],
            &catalog,
            true,
        )
        .unwrap_err();
        assert!(matches!(err_launcher, DebloatError::ProtectedPackage(_)));

        // Even with an empty catalog, hardcoded protected floor still blocks critical packages.
        let empty_catalog = DebloatCatalog {
            schema_version: 1,
            updated_at: "2026-12-20".into(),
            default_action: "disable".into(),
            disable_command_template: "".into(),
            restore_command_template: "".into(),
            safety_notes: vec![],
            categories: vec![],
            packages: vec![],
        };
        let err_floor =
            evaluate_disable_guardrails(&["com.android.systemui".into()], &empty_catalog, true)
                .unwrap_err();
        assert!(matches!(err_floor, DebloatError::ProtectedPackage(_)));

        let err_launcher_floor = evaluate_disable_guardrails(
            &["com.google.android.tvlauncher".into()],
            &empty_catalog,
            true,
        )
        .unwrap_err();
        assert!(matches!(
            err_launcher_floor,
            DebloatError::ProtectedPackage(_)
        ));
    }

    #[test]
    fn detects_pm_errors_even_on_zero_exit_code() {
        assert!(is_pm_mutation_ok(
            "Package com.example.app new state: disabled-user",
            ""
        ));
        assert!(!is_pm_mutation_ok(
            "java.lang.SecurityException: Cannot disable protected package",
            ""
        ));
        assert!(!is_pm_mutation_ok("Error: unknown package: com.nope", ""));
    }

    #[test]
    fn enforces_caution_confirmation_gate() {
        let catalog = load_debloat_catalog(None).unwrap();

        let err = evaluate_disable_guardrails(
            &["com.google.android.tvrecommendations".into()],
            &catalog,
            false,
        )
        .unwrap_err();
        assert!(matches!(err, DebloatError::CautionConfirmationRequired(_)));

        let ok = evaluate_disable_guardrails(
            &["com.google.android.tvrecommendations".into()],
            &catalog,
            true,
        )
        .unwrap();
        assert_eq!(ok, vec!["com.google.android.tvrecommendations".to_string()]);
    }

    #[test]
    fn allows_safe_packages_and_deduplicates() {
        let catalog = load_debloat_catalog(None).unwrap();
        let ok = evaluate_disable_guardrails(
            &[
                "com.google.android.feedback".into(),
                "com.android.printspooler".into(),
                "com.google.android.feedback".into(),
            ],
            &catalog,
            false,
        )
        .unwrap();
        assert_eq!(
            ok,
            vec![
                "com.google.android.feedback".to_string(),
                "com.android.printspooler".to_string()
            ]
        );
    }

    #[test]
    fn rejects_empty_and_malicious_package_lists() {
        let catalog = load_debloat_catalog(None).unwrap();
        assert!(evaluate_disable_guardrails(&[], &catalog, true).is_err());
        assert!(evaluate_disable_guardrails(&["com.foo;rm -rf /".into()], &catalog, true).is_err());
        assert!(evaluate_disable_guardrails(&["--help".into()], &catalog, true).is_err());
    }
}
