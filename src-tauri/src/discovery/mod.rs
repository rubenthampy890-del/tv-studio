pub mod mdns;
pub mod scanner;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::adb::ConnectionMode;

pub type DeviceFoundCallback = Arc<dyn Fn(DiscoveredDevice) + Send + Sync>;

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

/// Priority for merging duplicate `(host, port)` discoveries: mDNS metadata beats bare TCP hits.
fn source_priority(source: DiscoverySource) -> u8 {
    match source {
        DiscoverySource::TcpScan => 0,
        DiscoverySource::MdnsPairing => 1,
        DiscoverySource::MdnsConnect => 2,
    }
}

/// Merges TCP scan results and mDNS results, deduplicating by `(host, port)` while preserving
/// richer metadata (service name, model hint) and latency measurements.
pub fn merge_discovered_devices(
    tcp_devices: Vec<DiscoveredDevice>,
    mdns_devices: Vec<DiscoveredDevice>,
) -> Vec<DiscoveredDevice> {
    let mut merged: BTreeMap<(String, u16), DiscoveredDevice> = BTreeMap::new();

    for device in tcp_devices.into_iter().chain(mdns_devices) {
        let key = (device.host.clone(), device.port);
        match merged.get_mut(&key) {
            Some(existing) => {
                if source_priority(device.source) > source_priority(existing.source) {
                    let latency = existing.latency_ms.or(device.latency_ms);
                    *existing = device;
                    existing.latency_ms = latency;
                } else {
                    if existing.service_name.is_none() {
                        existing.service_name = device.service_name;
                    }
                    if existing.model_hint.is_none() {
                        existing.model_hint = device.model_hint;
                    }
                    if existing.latency_ms.is_none() {
                        existing.latency_ms = device.latency_ms;
                    }
                }
            }
            None => {
                merged.insert(key, device);
            }
        }
    }

    merged.into_values().collect()
}

/// Runs the TCP `/24` port `:5555` scan and mDNS Wireless Debugging browse in parallel.
/// mDNS failures are surfaced as non-fatal `warnings`.
pub async fn discover_all(
    timeout_ms: Option<u64>,
    on_device: Option<DeviceFoundCallback>,
) -> Result<DiscoveryResult, String> {
    let started = Instant::now();
    let tcp_cb = on_device.clone();
    let mdns_cb = on_device;

    let (tcp_res, mdns_res) = tokio::join!(
        scanner::scan_subnet(None, None, tcp_cb),
        mdns::discover_mdns(timeout_ms, mdns_cb)
    );

    let mut warnings = mdns_res.warnings;
    let mdns_devices: Vec<DiscoveredDevice> = mdns_res
        .services
        .iter()
        .map(mdns::mdns_entry_to_discovered)
        .collect();

    let (tcp_devices, subnet) = match tcp_res {
        Ok(res) => {
            warnings.extend(res.warnings);
            (res.devices, res.subnet)
        }
        Err(err) => {
            if mdns_devices.is_empty() && !warnings.is_empty() {
                return Err(format!("{err}; {}", warnings.join(" ")));
            }
            warnings.push(format!("Subnet TCP scan skipped: {err}"));
            (Vec::new(), None)
        }
    };

    let devices = merge_discovered_devices(tcp_devices, mdns_devices);
    let duration_ms = started.elapsed().as_millis() as u64;

    Ok(DiscoveryResult {
        devices,
        subnet,
        warnings,
        duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_duplicate_endpoints_preferring_mdns_metadata() {
        let tcp = vec![DiscoveredDevice {
            host: "192.168.1.50".into(),
            port: 5555,
            source: DiscoverySource::TcpScan,
            suggested_mode: ConnectionMode::LegacyTcp,
            service_name: None,
            model_hint: None,
            latency_ms: Some(12),
        }];
        let mdns = vec![DiscoveredDevice {
            host: "192.168.1.50".into(),
            port: 5555,
            source: DiscoverySource::MdnsConnect,
            suggested_mode: ConnectionMode::WirelessTls,
            service_name: Some("adb-xyz._adb-tls-connect._tcp.local.".into()),
            model_hint: Some("Chromecast".into()),
            latency_ms: None,
        }];

        let merged = merge_discovered_devices(tcp, mdns);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, DiscoverySource::MdnsConnect);
        assert_eq!(merged[0].latency_ms, Some(12));
        assert_eq!(merged[0].model_hint.as_deref(), Some("Chromecast"));
    }
}
