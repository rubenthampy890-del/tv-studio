use std::net::IpAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::runner::{AdbError, AdbRunner};

pub const LEGACY_ADB_PORT: u16 = 5555;
const PAIR_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(12);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const LIST_DEVICES_TIMEOUT: Duration = Duration::from_secs(8);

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

/// Validates and trims an IPv4/IPv6 literal or RFC-1123 hostname.
pub fn validate_host(host: &str) -> Result<String, AdbError> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err(AdbError::InvalidInput(
            "Host/IP address cannot be empty.".to_string(),
        ));
    }
    if trimmed.starts_with('-') {
        return Err(AdbError::InvalidInput(
            "Host/IP address cannot start with '-'.".to_string(),
        ));
    }
    if trimmed.len() > 253 {
        return Err(AdbError::InvalidInput(
            "Host/IP address is too long.".to_string(),
        ));
    }
    // Disallow whitespace, slashes, quotes, and shell metacharacters.
    if trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(
                c,
                '/' | '\\' | '"' | '\'' | ';' | '&' | '|' | '$' | '`' | '<' | '>' | '(' | ')'
            )
    }) {
        return Err(AdbError::InvalidInput(
            "Host/IP address contains invalid characters.".to_string(),
        ));
    }

    // Check IPv4 / IPv6 literal first.
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(ip.to_string());
    }

    // Otherwise validate as an RFC-1123 hostname (labels 1..=63 chars, alphanumeric or inner hyphen).
    if trimmed.contains(':') {
        return Err(AdbError::InvalidInput(
            "Enter a valid IPv4/IPv6 address or hostname without a port suffix.".to_string(),
        ));
    }
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(AdbError::InvalidInput(format!(
                "Invalid hostname label in '{trimmed}'."
            )));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(AdbError::InvalidInput(format!(
                "Hostname label cannot start or end with '-' in '{trimmed}'."
            )));
        }
        if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(AdbError::InvalidInput(format!(
                "Invalid character in hostname '{trimmed}'."
            )));
        }
    }

    Ok(trimmed.to_string())
}

/// Validates a TCP port (`1..=65535`).
pub fn validate_port(port: u16) -> Result<u16, AdbError> {
    if port == 0 {
        return Err(AdbError::InvalidInput(
            "Port must be between 1 and 65535.".to_string(),
        ));
    }
    Ok(port)
}

/// Validates an Android 11+ Wireless Debugging pairing code (exact 6 ASCII digits).
pub fn validate_pairing_code(code: &str) -> Result<String, AdbError> {
    if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
        Ok(code.to_string())
    } else {
        Err(AdbError::InvalidInput(
            "Pairing code must be exactly 6 digits (0-9).".to_string(),
        ))
    }
}

pub const MAX_SERIAL_LEN: usize = 256;

/// Validates an ADB device serial string (non-empty, bounded, strict safe character allowlist, no leading `-`).
pub fn validate_serial(serial: &str) -> Result<String, AdbError> {
    if serial.is_empty() {
        return Err(AdbError::InvalidInput(
            "Device serial cannot be empty.".to_string(),
        ));
    }
    if serial.len() > MAX_SERIAL_LEN {
        return Err(AdbError::InvalidInput(format!(
            "Device serial exceeds maximum length ({MAX_SERIAL_LEN})."
        )));
    }
    if serial.starts_with('-') {
        return Err(AdbError::InvalidInput(
            "Device serial cannot start with '-'.".to_string(),
        ));
    }
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '[' | ']' | '-'))
    {
        return Err(AdbError::InvalidInput(
            "Device serial contains invalid characters.".to_string(),
        ));
    }
    Ok(serial.to_string())
}

/// Formats `host` and `port` into an ADB endpoint, bracketing IPv6 literals.
pub fn format_endpoint(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// Attempts to extract `(host, port)` from an ADB serial like `192.168.1.50:5555` or `[::1]:5555`.
pub fn parse_endpoint_from_serial(serial: &str) -> (Option<String>, Option<u16>) {
    if let Some(rest) = serial.strip_prefix('[') {
        if let Some((ip_part, port_part)) = rest.split_once("]:") {
            if let Ok(port) = port_part.parse::<u16>() {
                if port > 0 && !ip_part.is_empty() {
                    return (Some(ip_part.to_string()), Some(port));
                }
            }
        }
        return (None, None);
    }

    if let Some((host_part, port_part)) = serial.rsplit_once(':') {
        // Guard against bare IPv6 strings without brackets.
        if !host_part.contains(':') {
            if let Ok(port) = port_part.parse::<u16>() {
                if port > 0 && !host_part.is_empty() {
                    return (Some(host_part.to_string()), Some(port));
                }
            }
        }
    }

    (None, None)
}

/// Infers whether a serial uses Android 11+ Wireless Debugging TLS or legacy TCP `:5555`.
pub fn infer_connection_mode(serial: &str, port: Option<u16>) -> ConnectionMode {
    if serial.contains("_adb-tls-connect._tcp") || serial.contains("_adb-tls-pairing._tcp") {
        return ConnectionMode::WirelessTls;
    }
    match port {
        Some(LEGACY_ADB_PORT) | None => ConnectionMode::LegacyTcp,
        Some(_) => ConnectionMode::WirelessTls,
    }
}

fn parse_device_state(raw: &str) -> AdbDeviceState {
    match raw {
        "device" => AdbDeviceState::Device,
        "unauthorized" => AdbDeviceState::Unauthorized,
        "offline" => AdbDeviceState::Offline,
        "authorizing" => AdbDeviceState::Authorizing,
        "connecting" => AdbDeviceState::Connecting,
        _ => AdbDeviceState::Unknown,
    }
}

/// Parses `adb devices -l` output into structured `AdbDeviceEntry` records.
pub fn parse_adb_devices_long(output: &str) -> Vec<AdbDeviceEntry> {
    let mut entries = Vec::new();

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("List of devices attached")
            || line.starts_with("* daemon ")
        {
            continue;
        }

        let mut tokens = line.split_whitespace();
        let Some(serial) = tokens.next() else {
            continue;
        };
        let Some(state_str) = tokens.next() else {
            continue;
        };

        let state = parse_device_state(state_str);
        let mut model = None;
        let mut device = None;
        let mut product = None;
        let mut transport_id = None;

        for token in tokens {
            if let Some((key, val)) = token.split_once(':') {
                let value = val.trim();
                if value.is_empty() {
                    continue;
                }
                match key {
                    "model" => model = Some(value.replace('_', " ")),
                    "device" => device = Some(value.to_string()),
                    "product" => product = Some(value.to_string()),
                    "transport_id" => transport_id = Some(value.to_string()),
                    _ => {}
                }
            }
        }

        let (host, port) = parse_endpoint_from_serial(serial);
        let connection_mode = infer_connection_mode(serial, port);

        entries.push(AdbDeviceEntry {
            serial: serial.to_string(),
            state,
            model,
            device,
            product,
            transport_id,
            host,
            port,
            connection_mode,
        });
    }

    entries
}

fn network_hint(message: &str) -> Option<&'static str> {
    let lower = message.to_ascii_lowercase();
    if [
        "no route to host",
        "host is down",
        "network is unreachable",
        "unreachable host",
    ]
    .iter()
    .any(|e| lower.contains(e))
    {
        Some("This computer cannot reach the TV. Check its current IP, Local Network permission and whether the router isolates Wi-Fi clients. Pairing needs a working network connection.")
    } else if lower.contains("permission denied") || lower.contains("operation not permitted") {
        Some("Check Local Network access for TV Studio and your firewall settings.")
    } else if lower.contains("connection refused") {
        Some("The port refused the connection. Enable network debugging on the TV or check the port shown in its debugging settings.")
    } else if lower.contains("timed out") {
        Some("No reply from that port. Check the TV address, port and whether both devices can communicate on the same network.")
    } else {
        None
    }
}

/// Pairs with an Android 11+ TV using Wireless Debugging (`adb pair <host>:<port> <code>`).
/// Never logs or persists the pairing code.
pub async fn pair_device(
    runner: &AdbRunner,
    request: &PairRequest,
) -> Result<PairResult, AdbError> {
    let host = validate_host(&request.host)?;
    let port = validate_port(request.port)?;
    let code = validate_pairing_code(&request.code)?;
    let endpoint = format_endpoint(&host, port);

    let output = runner
        .run_allow_nonzero(&["pair", &endpoint, &code], PAIR_TIMEOUT)
        .await?;

    let raw_combined = format!("{}\n{}", output.stdout.trim(), output.stderr.trim())
        .trim()
        .to_string();
    // Always scrub the 6-digit pairing code before returning output to UI/logs.
    let combined = raw_combined.replace(&code, "******");
    let lower = combined.to_ascii_lowercase();

    if output.exit_code == 0 && lower.contains("successfully paired") {
        return Ok(PairResult {
            success: true,
            host,
            port,
            raw_message: combined,
        });
    }

    let message = if combined.is_empty() {
        format!("Pairing failed with exit code {}.", output.exit_code)
    } else {
        combined
    };

    if let Some(hint) = network_hint(&message) {
        return Err(AdbError::PairingFailed(format!("{hint} {message}")));
    }
    Err(AdbError::PairingFailed(message))
}

/// Lists currently attached/connected ADB devices via `adb devices -l`.
pub async fn list_devices(runner: &AdbRunner) -> Result<Vec<AdbDeviceEntry>, AdbError> {
    let output = runner
        .run_with_timeout(&["devices", "-l"], LIST_DEVICES_TIMEOUT)
        .await?;
    Ok(parse_adb_devices_long(&output.stdout))
}

// ADB auto-connect can register an mDNS serial instead of the numeric endpoint.
// Match both address and port, and never select a device by model or list order.
fn wireless_serial(
    services: &str,
    host: &str,
    port: u16,
    devices: &[AdbDeviceEntry],
) -> Option<String> {
    let ip = host.parse::<IpAddr>().ok()?;
    let mut matches = crate::discovery::mdns::parse_adb_services(services)
        .into_iter()
        .filter(|item| {
            item.source == crate::discovery::DiscoverySource::MdnsConnect
                && item.host.parse::<IpAddr>().ok() == Some(ip)
                && item.port == port
        })
        .filter_map(|item| item.service_name)
        .map(|name| format!("{name}._adb-tls-connect._tcp"))
        .filter(|serial| {
            validate_serial(serial).is_ok()
                && devices
                    .iter()
                    .any(|d| d.serial == *serial && d.state == AdbDeviceState::Device)
        });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

/// Connects to an Android TV over TCP/IP or Wireless Debugging TLS (`adb connect <host>:<port>`).
pub async fn connect_device(
    runner: &AdbRunner,
    request: &ConnectRequest,
) -> Result<ConnectResult, AdbError> {
    let host = validate_host(&request.host)?;
    let port = validate_port(request.port)?;
    let endpoint = format_endpoint(&host, port);

    let started = std::time::Instant::now();
    let mut output = runner
        .run_allow_nonzero(&["connect", &endpoint], CONNECT_TIMEOUT)
        .await?;
    // Retry an early network failure once within the original time budget.
    // Never restart a handshake while the TV is waiting for approval.
    let first = format!("{} {}", output.stdout, output.stderr).to_ascii_lowercase();
    if [
        "no route to host",
        "host is down",
        "timed out",
        "network is unreachable",
    ]
    .iter()
    .any(|reason| first.contains(reason))
        && !first.contains("authenticate")
        && !first.contains("unauthorized")
        && started.elapsed() < Duration::from_secs(6)
    {
        tokio::time::sleep(Duration::from_millis(900)).await;
        if let Some(remaining) = CONNECT_TIMEOUT.checked_sub(started.elapsed()) {
            if let Ok(retry) = runner
                .run_allow_nonzero(&["connect", &endpoint], remaining)
                .await
            {
                output = retry;
            }
        }
    }

    let combined = format!("{}\n{}", output.stdout.trim(), output.stderr.trim())
        .trim()
        .to_string();
    let lower = combined.to_ascii_lowercase();

    let authentication_pending =
        lower.contains("failed to authenticate") || lower.contains("unauthorized");
    let connected = lower
        .lines()
        .any(|line| line.starts_with("connected to ") || line.starts_with("already connected to "));
    if !authentication_pending && (output.exit_code != 0 || !connected) {
        let hint = network_hint(&combined).unwrap_or(match request.mode {
            ConnectionMode::WirelessTls => "Use the current IP and connection port on the main Wireless debugging screen. If this computer is new, pair with a code first.",
            ConnectionMode::LegacyTcp => "Check that network debugging is enabled. If the TV shows Wireless debugging, use the port listed there.",
        });
        return Err(AdbError::ConnectionFailed(format!(
            "Could not connect to {endpoint}. {hint} {combined}"
        )));
    }

    // The transport may still be negotiating when adb connect returns.
    // Never mark it online until the device list confirms it.
    let mut state = AdbDeviceState::Unknown;
    let mut serial = endpoint.clone();
    for attempt in 0..=4 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        let devices = list_devices(runner).await?;
        state = devices
            .iter()
            .find(|d| d.serial == endpoint)
            .map_or(AdbDeviceState::Unknown, |d| d.state);
        if attempt == 4
            && request.mode == ConnectionMode::WirelessTls
            && matches!(state, AdbDeviceState::Unknown | AdbDeviceState::Offline)
            && devices
                .iter()
                .any(|d| d.serial.ends_with("._adb-tls-connect._tcp"))
        {
            if let Ok(services) = runner
                .run_with_timeout(&["mdns", "services"], Duration::from_secs(3))
                .await
            {
                if let Some(alias) = wireless_serial(&services.stdout, &host, port, &devices) {
                    serial = alias;
                    state = AdbDeviceState::Device;
                }
            }
        }
        if matches!(
            state,
            AdbDeviceState::Device | AdbDeviceState::Unauthorized | AdbDeviceState::Authorizing
        ) {
            break;
        }
    }
    if state != AdbDeviceState::Device
        && (authentication_pending
            || matches!(
                state,
                AdbDeviceState::Unauthorized | AdbDeviceState::Authorizing
            ))
    {
        if request.mode == ConnectionMode::WirelessTls {
            return Err(AdbError::PairingFailed("The TV did not accept this computer. Choose Pair with code and use a fresh code and pairing port.".into()));
        }
        state = AdbDeviceState::Unauthorized;
    }

    Ok(ConnectResult {
        success: matches!(
            state,
            AdbDeviceState::Device | AdbDeviceState::Unauthorized | AdbDeviceState::Authorizing
        ),
        serial,
        host,
        port,
        mode: request.mode,
        state,
        raw_message: combined,
    })
}

/// Disconnects a specific device serial, or all TCP devices when `serial` is `None`.
pub async fn disconnect_device(
    runner: &AdbRunner,
    serial: Option<&str>,
) -> Result<DisconnectResult, AdbError> {
    let (clean_serial, output) = match serial {
        Some(raw) => {
            let s = validate_serial(raw)?;
            let out = runner
                .run_with_timeout(&["disconnect", &s], DISCONNECT_TIMEOUT)
                .await?;
            (Some(s), out)
        }
        None => {
            let out = runner
                .run_with_timeout(&["disconnect"], DISCONNECT_TIMEOUT)
                .await?;
            (None, out)
        }
    };

    let raw_message = format!("{}\n{}", output.stdout.trim(), output.stderr.trim())
        .trim()
        .to_string();

    Ok(DisconnectResult {
        disconnected_serial: clean_serial,
        raw_message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wireless_alias_requires_matching_live_endpoint() {
        let services = "adb-tv _adb-tls-connect._tcp. 192.0.2.7:37110";
        let devices = parse_adb_devices_long("adb-tv._adb-tls-connect._tcp device model:TV");
        assert_eq!(
            wireless_serial(services, "192.0.2.7", 37110, &devices),
            Some(devices[0].serial.clone())
        );
        assert!(wireless_serial(services, "192.0.2.8", 37110, &devices).is_none());
        assert!(wireless_serial(services, "192.0.2.7", 37111, &devices).is_none());
        assert!(wireless_serial(services, "192.0.2.7", 37110, &[]).is_none());
    }

    #[test]
    fn separates_unreachable_tv_from_rejected_connection() {
        for reason in ["No route to host", "Host is down", "Network is unreachable"] {
            assert!(network_hint(reason).unwrap().contains("cannot reach"));
        }
        assert!(network_hint("Connection refused").unwrap().contains("port"));
        assert!(network_hint("failed to authenticate").is_none());
    }

    #[test]
    fn validates_hosts() {
        assert_eq!(validate_host("192.168.1.42").unwrap(), "192.168.1.42");
        assert_eq!(validate_host("  10.0.0.5  ").unwrap(), "10.0.0.5");
        assert_eq!(validate_host("::1").unwrap(), "::1");
        assert_eq!(
            validate_host("living-room-tv.local").unwrap(),
            "living-room-tv.local"
        );

        assert!(validate_host("").is_err());
        assert!(validate_host("   ").is_err());
        assert!(validate_host("-evil.local").is_err());
        assert!(validate_host("192.168.1.42; rm -rf /").is_err());
        assert!(validate_host("192.168.1.42:5555").is_err());
        assert!(validate_host("http://192.168.1.42").is_err());
    }

    #[test]
    fn validates_ports() {
        assert_eq!(validate_port(5555).unwrap(), 5555);
        assert_eq!(validate_port(1).unwrap(), 1);
        assert_eq!(validate_port(65535).unwrap(), 65535);
        assert!(validate_port(0).is_err());
    }

    #[test]
    fn validates_pairing_codes() {
        assert_eq!(validate_pairing_code("123456").unwrap(), "123456");
        assert_eq!(validate_pairing_code("000000").unwrap(), "000000");

        assert!(validate_pairing_code("12345").is_err());
        assert!(validate_pairing_code("1234567").is_err());
        assert!(validate_pairing_code("12a456").is_err());
        assert!(validate_pairing_code("123 45").is_err());
        assert!(validate_pairing_code(" 12345").is_err());
        assert!(validate_pairing_code("").is_err());
    }

    #[test]
    fn validates_serials() {
        assert_eq!(
            validate_serial("192.168.1.10:5555").unwrap(),
            "192.168.1.10:5555"
        );
        assert_eq!(
            validate_serial("adb-R58N-abcd._adb-tls-connect._tcp").unwrap(),
            "adb-R58N-abcd._adb-tls-connect._tcp"
        );
        assert!(validate_serial("").is_err());
        assert!(validate_serial("-s").is_err());
        assert!(validate_serial("192.168.1.10:5555 shell").is_err());
        assert!(validate_serial("192.168.1.10:5555;reboot").is_err());
        assert!(validate_serial("abc$(id)").is_err());
        assert!(validate_serial(&"a".repeat(MAX_SERIAL_LEN + 1)).is_err());
        assert!(validate_serial("abc\ndef").is_err());
    }

    #[test]
    fn formats_and_parses_endpoints() {
        assert_eq!(format_endpoint("192.168.1.10", 5555), "192.168.1.10:5555");
        assert_eq!(format_endpoint("::1", 37412), "[::1]:37412");

        assert_eq!(
            parse_endpoint_from_serial("192.168.1.10:5555"),
            (Some("192.168.1.10".into()), Some(5555))
        );
        assert_eq!(
            parse_endpoint_from_serial("[fe80::1]:40123"),
            (Some("fe80::1".into()), Some(40123))
        );
        assert_eq!(parse_endpoint_from_serial("emulator-5554"), (None, None));
        assert_eq!(
            parse_endpoint_from_serial("adb-abc._adb-tls-connect._tcp"),
            (None, None)
        );
    }

    #[test]
    fn parses_adb_devices_long_output() {
        let sample = "\
* daemon not running; starting now at tcp:5037
* daemon started successfully
List of devices attached
192.168.1.50:5555      device product:sabrina model:Chromecast_HD device:sabrina transport_id:1
192.168.1.88:41235     unauthorized transport_id:2
adb-12345-xyz._adb-tls-connect._tcp device product:google_tv model:BRAVIA_4K_VH2 device:BRAVIA_VH2 transport_id:3
192.168.1.99:5555      offline transport_id:4

";
        let entries = parse_adb_devices_long(sample);
        assert_eq!(entries.len(), 4);

        assert_eq!(entries[0].serial, "192.168.1.50:5555");
        assert_eq!(entries[0].state, AdbDeviceState::Device);
        assert_eq!(entries[0].model.as_deref(), Some("Chromecast HD"));
        assert_eq!(entries[0].device.as_deref(), Some("sabrina"));
        assert_eq!(entries[0].product.as_deref(), Some("sabrina"));
        assert_eq!(entries[0].transport_id.as_deref(), Some("1"));
        assert_eq!(entries[0].host.as_deref(), Some("192.168.1.50"));
        assert_eq!(entries[0].port, Some(5555));
        assert_eq!(entries[0].connection_mode, ConnectionMode::LegacyTcp);

        assert_eq!(entries[1].state, AdbDeviceState::Unauthorized);
        assert_eq!(entries[1].port, Some(41235));
        assert_eq!(entries[1].connection_mode, ConnectionMode::WirelessTls);

        assert_eq!(entries[2].state, AdbDeviceState::Device);
        assert_eq!(entries[2].model.as_deref(), Some("BRAVIA 4K VH2"));
        assert_eq!(entries[2].connection_mode, ConnectionMode::WirelessTls);
        assert_eq!(entries[2].host, None);

        assert_eq!(entries[3].state, AdbDeviceState::Offline);
        assert_eq!(entries[3].connection_mode, ConnectionMode::LegacyTcp);
    }

    #[test]
    fn parses_empty_adb_devices_list() {
        let sample = "List of devices attached\n\n";
        assert!(parse_adb_devices_long(sample).is_empty());
    }
}
