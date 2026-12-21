use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::adb::ConnectionMode;

use super::{DeviceFoundCallback, DiscoveredDevice, DiscoveryResult, DiscoverySource, SubnetInfo};

pub const DEFAULT_ADB_PORT: u16 = 5555;
pub const DEFAULT_SCAN_TIMEOUT_MS: u64 = 350;
pub const DEFAULT_MAX_CONCURRENCY: usize = 64;

/// Returns `true` when an interface name looks like a virtual, container, bridge, tunnel, or WSL adapter.
pub fn is_virtual_interface_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("docker")
        || lower.starts_with("br-")
        || lower.starts_with("bridge")
        || lower.starts_with("veth")
        || lower.starts_with("virbr")
        || lower.starts_with("tun")
        || lower.starts_with("tap")
        || lower.starts_with("utun")
        || lower.starts_with("vmnet")
        || lower.starts_with("vboxnet")
        || lower.starts_with("cni")
        || lower.starts_with("flannel")
        || lower.starts_with("tailscale")
        || lower.starts_with("wg")
        || lower.contains("wsl")
        || lower.contains("vethernet")
        || lower.contains("hyper-v")
        || lower.contains("loopback")
}

fn is_usable_lan_ipv4(ip: Ipv4Addr) -> bool {
    !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_unspecified()
        && !ip.is_multicast()
        && !ip.is_broadcast()
}

fn select_lan_ipv4(ifaces: Vec<(String, IpAddr)>, routed: Option<IpAddr>) -> Option<Ipv4Addr> {
    ifaces
        .into_iter()
        .filter_map(|(name, addr)| {
            let IpAddr::V4(ip) = addr else { return None };
            if is_virtual_interface_name(&name) || !is_usable_lan_ipv4(ip) {
                return None;
            }
            Some(ip)
        })
        .min_by_key(|ip| (!ip.is_private(), Some(IpAddr::V4(*ip)) != routed))
}

/// On macOS local_ip() returns the first non-loopback interface, which
/// can be a Thunderbolt bridge. Ask the kernel for its outgoing address
/// with an unconnected UDP socket and a documentation IP. No packet is sent.
pub fn detect_local_ipv4() -> Result<Ipv4Addr, String> {
    let routed = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
            socket.local_addr()
        })
        .ok()
        .map(|addr| addr.ip());
    let ifaces = local_ip_address::list_afinet_netifas()
        .map_err(|e| format!("Could not list network interfaces: {e}"))?;
    select_lan_ipv4(ifaces, routed).ok_or_else(|| {
        "No active LAN IPv4 address found. Connect to Wi-Fi or Ethernet and scan again.".into()
    })
}

/// Parses a user-supplied IPv4 address or `/24` CIDR string into `(base_ipv4, cidr_string)`.
pub fn parse_subnet_override(input: &str) -> Result<(Ipv4Addr, String), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Subnet override cannot be empty.".to_string());
    }

    let (ip_part, prefix_part) = match trimmed.split_once('/') {
        Some((ip, prefix)) => (ip.trim(), Some(prefix.trim())),
        None => (trimmed, None),
    };

    if let Some(prefix) = prefix_part {
        if prefix != "24" {
            return Err(format!(
                "Only /24 subnets are supported for fast LAN scanning (got '/{prefix}')."
            ));
        }
    }

    let ip: Ipv4Addr = ip_part
        .parse()
        .map_err(|_| format!("Invalid IPv4 subnet address '{trimmed}'."))?;
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return Err(format!(
            "Subnet override '{trimmed}' cannot be a loopback, unspecified, multicast, or broadcast address."
        ));
    }
    let octets = ip.octets();
    let cidr = format!("{}.{}.{}.0/24", octets[0], octets[1], octets[2]);
    Ok((ip, cidr))
}

/// Generates all usable host addresses (`.1` through `.254`) for the `/24` subnet containing `ip`,
/// optionally excluding the host machine's own IP.
pub fn generate_slash24_hosts(ip: Ipv4Addr, exclude_self: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    let [a, b, c, _] = ip.octets();
    (1u8..=254u8)
        .map(|d| Ipv4Addr::new(a, b, c, d))
        .filter(|addr| Some(*addr) != exclude_self)
        .collect()
}

/// Clamps per-host TCP scan timeout to safe bounds (`100..=5000` ms).
pub fn clamp_scan_timeout_ms(timeout_ms: Option<u64>) -> u64 {
    timeout_ms
        .unwrap_or(DEFAULT_SCAN_TIMEOUT_MS)
        .clamp(100, 5000)
}

/// Scans the local `/24` subnet (or `subnet_override`) for open TCP port `5555` hosts with bounded concurrency.
pub async fn scan_subnet(
    subnet_override: Option<&str>,
    timeout_ms: Option<u64>,
    on_device: Option<DeviceFoundCallback>,
) -> Result<DiscoveryResult, String> {
    let started = Instant::now();
    let per_host_timeout = Duration::from_millis(clamp_scan_timeout_ms(timeout_ms));

    let (local_ip, base_ip, cidr, exclude_self) = match subnet_override {
        Some(raw) if !raw.trim().is_empty() => {
            let (base, cidr) = parse_subnet_override(raw)?;
            let detected = detect_local_ipv4().ok();
            let exclude = detected.filter(|loc| {
                let [a, b, c, _] = loc.octets();
                let [x, y, z, _] = base.octets();
                a == x && b == y && c == z
            });
            (detected.unwrap_or(base).to_string(), base, cidr, exclude)
        }
        _ => {
            let local = detect_local_ipv4()?;
            let [a, b, c, _] = local.octets();
            let cidr = format!("{a}.{b}.{c}.0/24");
            (local.to_string(), local, cidr, Some(local))
        }
    };

    let hosts = generate_slash24_hosts(base_ip, exclude_self);
    let hosts_scanned = hosts.len() as u32;
    let semaphore = Arc::new(Semaphore::new(DEFAULT_MAX_CONCURRENCY));
    let mut join_set = JoinSet::new();
    let denied = Arc::new(std::sync::atomic::AtomicBool::new(false));

    for host in hosts {
        let sem = Arc::clone(&semaphore);
        let denied = Arc::clone(&denied);
        let cb = on_device.clone();
        join_set.spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return None;
            };
            let addr = SocketAddr::new(IpAddr::V4(host), DEFAULT_ADB_PORT);
            let probe_start = Instant::now();
            match tokio::time::timeout(per_host_timeout, TcpStream::connect(addr)).await {
                Ok(Ok(stream)) => {
                    drop(stream);
                    let device = DiscoveredDevice {
                        host: host.to_string(),
                        port: DEFAULT_ADB_PORT,
                        source: DiscoverySource::TcpScan,
                        suggested_mode: ConnectionMode::LegacyTcp,
                        service_name: None,
                        model_hint: None,
                        latency_ms: Some(probe_start.elapsed().as_millis() as u64),
                    };
                    if let Some(callback) = cb {
                        callback(device.clone());
                    }
                    Some(device)
                }
                Ok(Err(err)) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                    denied.store(true, std::sync::atomic::Ordering::Relaxed);
                    None
                }
                _ => None,
            }
        });
    }

    let mut devices = Vec::new();
    while let Some(res) = join_set.join_next().await {
        if let Ok(Some(device)) = res {
            devices.push(device);
        }
    }

    devices.sort_by_key(|d| d.host.parse::<Ipv4Addr>().ok());

    Ok(DiscoveryResult {
        devices,
        subnet: Some(SubnetInfo {
            local_ip,
            cidr,
            hosts_scanned,
        }),
        warnings: if denied.load(std::sync::atomic::Ordering::Relaxed) {
            vec!["The system blocked local connections during discovery. Check Local Network permission for TV Studio and your firewall settings.".into()]
        } else {
            Vec::new()
        },
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_slash24_hosts_excluding_self() {
        let self_ip = Ipv4Addr::new(192, 168, 1, 42);
        let hosts = generate_slash24_hosts(self_ip, Some(self_ip));
        assert_eq!(hosts.len(), 253);
        assert!(hosts.contains(&Ipv4Addr::new(192, 168, 1, 1)));
        assert!(hosts.contains(&Ipv4Addr::new(192, 168, 1, 254)));
        assert!(!hosts.contains(&self_ip));
        assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 0)));
        assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 255)));
    }

    #[test]
    fn generates_all_254_hosts_when_not_excluding_self() {
        let hosts = generate_slash24_hosts(Ipv4Addr::new(10, 0, 5, 1), None);
        assert_eq!(hosts.len(), 254);
    }

    #[test]
    fn parses_subnet_overrides() {
        let (ip, cidr) = parse_subnet_override("192.168.1.0/24").unwrap();
        assert_eq!(ip, Ipv4Addr::new(192, 168, 1, 0));
        assert_eq!(cidr, "192.168.1.0/24");

        let (ip2, cidr2) = parse_subnet_override(" 10.20.30.77 ").unwrap();
        assert_eq!(ip2, Ipv4Addr::new(10, 20, 30, 77));
        assert_eq!(cidr2, "10.20.30.0/24");

        assert!(parse_subnet_override("192.168.1.0/16").is_err());
        assert!(parse_subnet_override("127.0.0.1/24").is_err());
        assert!(parse_subnet_override("0.0.0.0/24").is_err());
        assert!(parse_subnet_override("224.0.0.1/24").is_err());
        assert!(parse_subnet_override("255.255.255.255/24").is_err());
        assert!(parse_subnet_override("not-an-ip").is_err());
        assert!(parse_subnet_override("").is_err());
    }

    #[test]
    fn clamps_scan_timeout() {
        assert_eq!(clamp_scan_timeout_ms(None), DEFAULT_SCAN_TIMEOUT_MS);
        assert_eq!(clamp_scan_timeout_ms(Some(10)), 100);
        assert_eq!(clamp_scan_timeout_ms(Some(99_999)), 5000);
        assert_eq!(clamp_scan_timeout_ms(Some(500)), 500);
    }

    #[test]
    fn prefers_wifi_route_over_thunderbolt_and_vm_bridges() {
        let wifi = Ipv4Addr::new(192, 168, 1, 42);
        let ifaces = vec![
            ("bridge0".into(), IpAddr::from([192, 168, 3, 1])),
            ("bridge100".into(), IpAddr::from([192, 168, 2, 1])),
            ("en0".into(), IpAddr::V4(wifi)),
        ];
        assert_eq!(select_lan_ipv4(ifaces.clone(), None), Some(wifi));
        let mut multiple = ifaces;
        multiple.insert(0, ("en3".into(), IpAddr::from([10, 0, 0, 9])));
        assert_eq!(
            select_lan_ipv4(multiple, Some(IpAddr::V4(wifi))),
            Some(wifi)
        );
    }

    #[test]
    fn filters_virtual_and_container_interface_names() {
        assert!(is_virtual_interface_name("docker0"));
        assert!(is_virtual_interface_name("br-9a12ef"));
        assert!(is_virtual_interface_name("veth0a1b2"));
        assert!(is_virtual_interface_name("virbr0"));
        assert!(is_virtual_interface_name("tun0"));
        assert!(is_virtual_interface_name("tap0"));
        assert!(is_virtual_interface_name("vEthernet (WSL)"));
        assert!(!is_virtual_interface_name("en0"));
        assert!(!is_virtual_interface_name("wlan0"));
        assert!(!is_virtual_interface_name("eth0"));
        assert!(!is_virtual_interface_name("Wi-Fi"));
    }
}
