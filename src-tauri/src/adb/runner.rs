use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use thiserror::Error;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use super::pairing::validate_serial;
use super::sidecar::{resolve_adb, ResolvedAdb};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_ADB_TIMEOUT: Duration = Duration::from_secs(12);
pub const MAX_STDOUT_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
pub const MAX_STDERR_BYTES: u64 = 1024 * 1024; // 1 MiB

#[derive(Debug, Clone, Error)]
pub enum AdbError {
    #[error("{0}")]
    NotFound(String),

    #[error("ADB command `{command}` timed out after {timeout_ms}ms")]
    Timeout { command: String, timeout_ms: u64 },

    #[error("{0}")]
    InvalidInput(String),

    #[error("ADB command `{command}` failed (exit {exit_code:?}): {stderr}")]
    CommandFailed {
        command: String,
        exit_code: Option<i32>,
        stdout: String,
        stderr: String,
    },

    #[error("{0}")]
    PairingFailed(String),

    #[error("{0}")]
    ConnectionFailed(String),

    #[error("{0}")]
    DeviceUnauthorized(String),

    #[error("{0}")]
    DeviceOffline(String),

    #[error("Failed to execute ADB process: {0}")]
    Io(String),
}

impl AdbError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            AdbError::NotFound(_) => "ADB_NOT_FOUND",
            AdbError::Timeout { .. } => "ADB_TIMEOUT",
            AdbError::InvalidInput(_) => "INVALID_INPUT",
            AdbError::CommandFailed { .. } | AdbError::Io(_) => "ADB_COMMAND_FAILED",
            AdbError::PairingFailed(_) => "PAIRING_FAILED",
            AdbError::ConnectionFailed(_) => "CONNECTION_FAILED",
            AdbError::DeviceUnauthorized(_) => "DEVICE_UNAUTHORIZED",
            AdbError::DeviceOffline(_) => "DEVICE_OFFLINE",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        !matches!(self, AdbError::NotFound(_))
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            AdbError::CommandFailed {
                exit_code,
                stdout,
                stderr,
                ..
            } => {
                let mut parts = Vec::new();
                if let Some(code) = exit_code {
                    parts.push(format!("exit={code}"));
                }
                if !stderr.trim().is_empty() {
                    parts.push(format!("stderr={}", stderr.trim()));
                } else if !stdout.trim().is_empty() {
                    parts.push(format!("stdout={}", stdout.trim()));
                }
                if parts.is_empty() {
                    None
                } else {
                    Some(parts.join("; "))
                }
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdbOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

#[derive(Debug, Clone)]
pub struct AdbRunner {
    binary: ResolvedAdb,
    default_timeout: Duration,
}

impl AdbRunner {
    pub fn new(binary: ResolvedAdb) -> Self {
        Self {
            binary,
            default_timeout: DEFAULT_ADB_TIMEOUT,
        }
    }

    pub fn from_system_or_bundled(resource_dir: Option<&Path>) -> Result<Self, AdbError> {
        let resolved = resolve_adb(resource_dir)?;
        Ok(Self::new(resolved))
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.default_timeout = timeout;
        self
    }

    pub fn binary(&self) -> &ResolvedAdb {
        &self.binary
    }

    /// Runs `adb` with discrete argument tokens (never through a shell) using the default timeout.
    pub async fn run(&self, args: &[&str]) -> Result<AdbOutput, AdbError> {
        self.run_with_timeout(args, self.default_timeout).await
    }

    /// Runs `adb` with discrete argument tokens and a strict wall-clock timeout.
    pub async fn run_with_timeout(
        &self,
        args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, AdbError> {
        let output = self.exec_raw(args, timeout).await?;
        if output.exit_code == 0 {
            return Ok(output);
        }

        let cmd_label = redact_command_for_log(args);
        if let Some(mapped) = classify_device_state_error(&output.stderr, &output.stdout) {
            return Err(mapped);
        }

        Err(AdbError::CommandFailed {
            command: cmd_label,
            exit_code: Some(output.exit_code),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    /// Runs `adb` allowing non-zero exit codes (caller inspects `exit_code`, `stdout`, and `stderr`).
    pub async fn run_allow_nonzero(
        &self,
        args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, AdbError> {
        self.exec_raw(args, timeout).await
    }

    /// Runs an `adb` command scoped to a specific validated device serial (`adb -s <serial> ...`).
    pub async fn run_for_serial(
        &self,
        serial: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, AdbError> {
        let clean_serial = validate_serial(serial)?;
        let mut full_args = Vec::with_capacity(args.len() + 2);
        full_args.push("-s");
        full_args.push(&clean_serial);
        full_args.extend_from_slice(args);
        self.run_with_timeout(&full_args, timeout).await
    }

    /// Runs `adb -s <serial> shell <shell_args...>` using discrete arguments (no shell interpolation).
    pub async fn shell(
        &self,
        serial: &str,
        shell_args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, AdbError> {
        let clean_serial = validate_serial(serial)?;
        let mut full_args = Vec::with_capacity(shell_args.len() + 3);
        full_args.push("-s");
        full_args.push(&clean_serial);
        full_args.push("shell");
        full_args.extend_from_slice(shell_args);
        self.run_with_timeout(&full_args, timeout).await
    }

    /// Runs `adb -s <serial> shell <shell_args...>` without treating non-zero exit codes as hard errors.
    pub async fn shell_allow_nonzero(
        &self,
        serial: &str,
        shell_args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, AdbError> {
        let clean_serial = validate_serial(serial)?;
        let mut full_args = Vec::with_capacity(shell_args.len() + 3);
        full_args.push("-s");
        full_args.push(&clean_serial);
        full_args.push("shell");
        full_args.extend_from_slice(shell_args);
        self.run_allow_nonzero(&full_args, timeout).await
    }

    async fn exec_raw(&self, args: &[&str], timeout: Duration) -> Result<AdbOutput, AdbError> {
        let mut cmd = Command::new(&self.binary.path);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            AdbError::Io(format!(
                "Unable to spawn `{}`: {e}",
                self.binary.path.display()
            ))
        })?;

        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();

        let read_and_wait = async {
            let stdout_fut = async move {
                let mut buf = Vec::new();
                if let Some(pipe) = stdout_pipe.take() {
                    pipe.take(MAX_STDOUT_BYTES + 1)
                        .read_to_end(&mut buf)
                        .await?;
                }
                if buf.len() as u64 > MAX_STDOUT_BYTES {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "ADB stdout exceeded the 16 MiB safety limit.",
                    ));
                }
                Ok::<Vec<u8>, std::io::Error>(buf)
            };
            let stderr_fut = async move {
                let mut buf = Vec::new();
                if let Some(pipe) = stderr_pipe.take() {
                    pipe.take(MAX_STDERR_BYTES + 1)
                        .read_to_end(&mut buf)
                        .await?;
                }
                if buf.len() as u64 > MAX_STDERR_BYTES {
                    buf.truncate(MAX_STDERR_BYTES as usize);
                }
                Ok::<Vec<u8>, std::io::Error>(buf)
            };

            let (stdout_res, stderr_res, status_res) =
                tokio::join!(stdout_fut, stderr_fut, child.wait());
            let stdout_bytes = stdout_res?;
            let stderr_bytes = stderr_res?;
            let status = status_res?;
            Ok::<AdbOutput, std::io::Error>(AdbOutput {
                stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
                stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
                exit_code: status.code().unwrap_or(-1),
            })
        };

        match tokio::time::timeout(timeout, read_and_wait).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(e)) => Err(AdbError::Io(e.to_string())),
            Err(_) => {
                // `read_and_wait` has been dropped; attempt explicit kill is handled by `kill_on_drop(true)`.
                Err(AdbError::Timeout {
                    command: redact_command_for_log(args),
                    timeout_ms: timeout.as_millis() as u64,
                })
            }
        }
    }
}

/// Redacts the Wireless Debugging 6-digit pairing code if present so it is never leaked into errors/logs.
pub fn redact_command_for_log(args: &[&str]) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(args.len());
    let mut saw_pair = false;
    let mut pair_positional = 0usize;

    for arg in args {
        if !saw_pair && *arg == "pair" {
            saw_pair = true;
            parts.push(arg);
            continue;
        }
        if saw_pair {
            pair_positional += 1;
            if pair_positional == 2 {
                parts.push("******");
                continue;
            }
        }
        parts.push(arg);
    }

    parts.join(" ")
}

/// Maps common ADB device-state stderr messages into typed `AdbError` variants.
pub fn classify_device_state_error(stderr: &str, stdout: &str) -> Option<AdbError> {
    let lower = format!("{}\n{}", stderr, stdout).to_ascii_lowercase();
    if lower.contains("device unauthorized")
        || lower.contains("unauthorized") && lower.contains("adb")
    {
        return Some(AdbError::DeviceUnauthorized(
            "TV is unauthorized. Approve the debugging prompt on your TV screen and try again."
                .to_string(),
        ));
    }
    if lower.contains("device offline") || lower.contains("protocol fault") {
        return Some(AdbError::DeviceOffline(
            "TV is offline or disconnected. Reconnect to your TV and try again.".to_string(),
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_pairing_code_in_command_labels() {
        let args = ["pair", "192.168.1.50:40123", "834921"];
        assert_eq!(
            redact_command_for_log(&args),
            "pair 192.168.1.50:40123 ******"
        );
    }

    #[test]
    fn leaves_non_pair_commands_unredacted() {
        let args = ["-s", "192.168.1.50:5555", "shell", "getprop"];
        assert_eq!(
            redact_command_for_log(&args),
            "-s 192.168.1.50:5555 shell getprop"
        );
    }

    #[test]
    fn classifies_unauthorized_and_offline_errors() {
        let unauth = classify_device_state_error("adb: device unauthorized.\n", "");
        assert!(matches!(unauth, Some(AdbError::DeviceUnauthorized(_))));

        let offline = classify_device_state_error("error: device offline", "");
        assert!(matches!(offline, Some(AdbError::DeviceOffline(_))));

        let other = classify_device_state_error("error: closed", "");
        assert!(other.is_none());
    }

    #[test]
    fn error_code_strings_match_contract() {
        assert_eq!(
            AdbError::NotFound("x".into()).error_code_str(),
            "ADB_NOT_FOUND"
        );
        assert_eq!(
            AdbError::Timeout {
                command: "x".into(),
                timeout_ms: 100
            }
            .error_code_str(),
            "ADB_TIMEOUT"
        );
        assert_eq!(
            AdbError::InvalidInput("x".into()).error_code_str(),
            "INVALID_INPUT"
        );
        assert_eq!(
            AdbError::PairingFailed("x".into()).error_code_str(),
            "PAIRING_FAILED"
        );
        assert_eq!(
            AdbError::ConnectionFailed("x".into()).error_code_str(),
            "CONNECTION_FAILED"
        );
        assert_eq!(
            AdbError::DeviceUnauthorized("x".into()).error_code_str(),
            "DEVICE_UNAUTHORIZED"
        );
        assert_eq!(
            AdbError::DeviceOffline("x".into()).error_code_str(),
            "DEVICE_OFFLINE"
        );
    }
}
