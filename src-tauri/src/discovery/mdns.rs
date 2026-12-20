use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent};

use crate::adb::ConnectionMode;

use super::{
    DeviceFoundCallback, DiscoveredDevice, DiscoverySource, MdnsDiscoveryResult, MdnsServiceEntry,
    MdnsServiceKind,
};

pub const ADB_TLS_CONNECT_SERVICE: &str = "_adb-tls-connect._tcp.local.";
pub const ADB_TLS_PAIRING_SERVICE: &str = "_adb-tls-pairing._tcp.local.";
pub const DEFAULT_MDNS_TIMEOUT_MS: u64 = 3000;
const MAX_MDNS_SERVICES: usize = 100;
const MAX_MDNS_PROPERTIES: usize = 32;
const MAX_MDNS_PROP_LEN: usize = 256;

/// Clamps mDNS browse duration to contract bounds (`500..=15000` ms).
pub fn clamp_mdns_timeout_ms(timeout_ms: Option<u64>) -> u64 {
    timeout_ms
        .unwrap_or(DEFAULT_MDNS_TIMEOUT_MS)
        .clamp(500, 15_000)
}

/// Converts a resolved mDNS service entry into a unified `DiscoveredDevice`.
pub fn mdns_entry_to_discovered(entry: &MdnsServiceEntry) -> DiscoveredDevice {
    let source = match entry.kind {
        MdnsServiceKind::Connect => DiscoverySource::MdnsConnect,
        MdnsServiceKind::Pairing => DiscoverySource::MdnsPairing,
    };

    let model_hint = entry
        .properties
        .get("md")
        .or_else(|| entry.properties.get("model"))
        .or_else(|| entry.properties.get("name"))
        .cloned()
        .filter(|s| !s.trim().is_empty());

    DiscoveredDevice {
        host: entry.host.clone(),
        port: entry.port,
        source,
        suggested_mode: ConnectionMode::WirelessTls,
        service_name: Some(entry.service_name.clone()),
        model_hint,
        latency_ms: None,
    }
}

/// The ADB daemon may have cached a service before our short browse began.
/// Accept only the two Wireless Debugging service types and numeric endpoints.
pub fn parse_adb_services(output: &str) -> Vec<DiscoveredDevice> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            let source = match fields.next()?.trim_end_matches('.') {
                "_adb-tls-connect._tcp" => DiscoverySource::MdnsConnect,
                "_adb-tls-pairing._tcp" => DiscoverySource::MdnsPairing,
                _ => return None,
            };
            let addr = fields.next()?.parse::<std::net::SocketAddr>().ok()?;
            let ip = addr.ip();
            if addr.port() == 0 || ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
                return None;
            }
            Some(DiscoveredDevice {
                host: ip.to_string(),
                port: addr.port(),
                source,
                suggested_mode: ConnectionMode::WirelessTls,
                service_name: Some(name.chars().take(MAX_MDNS_PROP_LEN).collect()),
                model_hint: None,
                latency_ms: None,
            })
        })
        .take(MAX_MDNS_SERVICES)
        .collect()
}

/// Browses `_adb-tls-connect._tcp.local.` and `_adb-tls-pairing._tcp.local.` via mDNS.
/// All failures (restricted network, missing multicast, OS Local Network denial) are returned
/// non-fatally inside `MdnsDiscoveryResult::warnings`.
pub async fn discover_mdns(
    timeout_ms: Option<u64>,
    on_device: Option<DeviceFoundCallback>,
) -> MdnsDiscoveryResult {
    let browse_duration = Duration::from_millis(clamp_mdns_timeout_ms(timeout_ms));
    let started = Instant::now();

    let join_res =
        tokio::task::spawn_blocking(move || browse_blocking(browse_duration, on_device)).await;

    let duration_ms = started.elapsed().as_millis() as u64;
    match join_res {
        Ok((services, warnings)) => MdnsDiscoveryResult {
            services,
            warnings,
            duration_ms,
        },
        Err(err) => MdnsDiscoveryResult {
            services: Vec::new(),
            warnings: vec![format!("mDNS discovery task failed: {err}")],
            duration_ms,
        },
    }
}

/// RAII guard guaranteeing `ServiceDaemon::shutdown()` is always called on scope exit (prevents
/// leaking mDNS background threads across repeated scans on macOS, Windows, and Linux).
struct DaemonGuard(Option<ServiceDaemon>);

impl DaemonGuard {
    fn as_ref(&self) -> &ServiceDaemon {
        self.0.as_ref().expect("daemon active until drop")
    }
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if let Some(daemon) = self.0.take() {
            let _ = daemon.stop_browse(ADB_TLS_CONNECT_SERVICE);
            let _ = daemon.stop_browse(ADB_TLS_PAIRING_SERVICE);
            let _ = daemon.shutdown();
        }
    }
}

fn browse_blocking(
    duration: Duration,
    on_device: Option<DeviceFoundCallback>,
) -> (Vec<MdnsServiceEntry>, Vec<String>) {
    let mut warnings = Vec::new();
    let daemon = match ServiceDaemon::new() {
        Ok(d) => DaemonGuard(Some(d)),
        Err(err) => {
            warnings.push(format!(
                "mDNS unavailable on this network or blocked by OS permissions: {err}"
            ));
            return (Vec::new(), warnings);
        }
    };

    let connect_rx = match daemon.as_ref().browse(ADB_TLS_CONNECT_SERVICE) {
        Ok(rx) => Some(rx),
        Err(err) => {
            warnings.push(format!("Failed to browse {ADB_TLS_CONNECT_SERVICE}: {err}"));
            None
        }
    };
    let pairing_rx = match daemon.as_ref().browse(ADB_TLS_PAIRING_SERVICE) {
        Ok(rx) => Some(rx),
        Err(err) => {
            warnings.push(format!("Failed to browse {ADB_TLS_PAIRING_SERVICE}: {err}"));
            None
        }
    };

    if connect_rx.is_none() && pairing_rx.is_none() {
        return (Vec::new(), warnings);
    }

    let mut seen: HashSet<(String, u16, u8)> = HashSet::new();
    let mut services: Vec<MdnsServiceEntry> = Vec::new();
    let deadline = Instant::now() + duration;

    while Instant::now() < deadline {
        let mut received_any = false;

        if let Some(ref rx) = connect_rx {
            while let Ok(event) = rx.try_recv() {
                received_any = true;
                handle_event(
                    event,
                    MdnsServiceKind::Connect,
                    &mut seen,
                    &mut services,
                    &on_device,
                );
            }
        }
        if let Some(ref rx) = pairing_rx {
            while let Ok(event) = rx.try_recv() {
                received_any = true;
                handle_event(
                    event,
                    MdnsServiceKind::Pairing,
                    &mut seen,
                    &mut services,
                    &on_device,
                );
            }
        }

        if !received_any {
            let remaining = deadline.saturating_duration_since(Instant::now());
            std::thread::sleep(remaining.min(Duration::from_millis(50)));
        }
    }

    drop(daemon);

    services.sort_by(|a, b| a.host.cmp(&b.host).then_with(|| a.port.cmp(&b.port)));
    (services, warnings)
}

fn handle_event(
    event: ServiceEvent,
    kind: MdnsServiceKind,
    seen: &mut HashSet<(String, u16, u8)>,
    services: &mut Vec<MdnsServiceEntry>,
    on_device: &Option<DeviceFoundCallback>,
) {
    let ServiceEvent::ServiceResolved(info) = event else {
        return;
    };

    let port = info.get_port();
    if port == 0 {
        return;
    }

    let service_name = info
        .get_fullname()
        .chars()
        .take(MAX_MDNS_PROP_LEN)
        .collect::<String>();
    let mut properties = BTreeMap::new();
    for prop in info.get_properties().iter().take(MAX_MDNS_PROPERTIES) {
        let key: String = prop.key().chars().take(64).collect();
        let val: String = prop.val_str().chars().take(MAX_MDNS_PROP_LEN).collect();
        properties.insert(key, val);
    }

    let kind_tag = match kind {
        MdnsServiceKind::Connect => 0u8,
        MdnsServiceKind::Pairing => 1u8,
    };

    let mut ipv4s: Vec<String> = info
        .get_addresses_v4()
        .into_iter()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast())
        .map(|ip| ip.to_string())
        .collect();
    ipv4s.sort();

    for host in ipv4s {
        if services.len() >= MAX_MDNS_SERVICES {
            break;
        }
        if !seen.insert((host.clone(), port, kind_tag)) {
            continue;
        }
        let entry = MdnsServiceEntry {
            service_name: service_name.clone(),
            kind,
            host,
            port,
            properties: properties.clone(),
        };
        if let Some(cb) = on_device {
            cb(mdns_entry_to_discovered(&entry));
        }
        services.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_adb_wireless_services_and_skips_unrelated_or_invalid_rows() {
        let devices = parse_adb_services(
            "List of discovered mdns services
adb-TV _adb-tls-connect._tcp. 192.0.2.7:35010
adb-TV _adb-tls-pairing._tcp 192.0.2.7:37012
other _http._tcp 192.0.2.3:80
bad _adb-tls-connect._tcp 192.0.2.7:0
bad _adb-tls-pairing._tcp invalid",
        );
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].source, DiscoverySource::MdnsConnect);
        assert_eq!(devices[0].port, 35010);
        assert_eq!(devices[1].source, DiscoverySource::MdnsPairing);
        assert_eq!(devices[1].port, 37012);
    }

    #[test]
    fn clamps_mdns_timeout() {
        assert_eq!(clamp_mdns_timeout_ms(None), DEFAULT_MDNS_TIMEOUT_MS);
        assert_eq!(clamp_mdns_timeout_ms(Some(100)), 500);
        assert_eq!(clamp_mdns_timeout_ms(Some(60_000)), 15_000);
        assert_eq!(clamp_mdns_timeout_ms(Some(4500)), 4500);
    }

    #[test]
    fn converts_mdns_entry_to_discovered_device() {
        let mut props = BTreeMap::new();
        props.insert("md".to_string(), "Chromecast".to_string());
        let entry = MdnsServiceEntry {
            service_name: "adb-abc._adb-tls-connect._tcp.local.".to_string(),
            kind: MdnsServiceKind::Connect,
            host: "192.168.1.50".to_string(),
            port: 37412,
            properties: props,
        };

        let dev = mdns_entry_to_discovered(&entry);
        assert_eq!(dev.host, "192.168.1.50");
        assert_eq!(dev.port, 37412);
        assert_eq!(dev.source, DiscoverySource::MdnsConnect);
        assert_eq!(dev.suggested_mode, ConnectionMode::WirelessTls);
        assert_eq!(dev.model_hint.as_deref(), Some("Chromecast"));
    }
}
