use crate::config::LanDiscoveryConfig;
use crate::crypto::DeviceIdentity;
use chrono::Utc;
use if_addrs::{IfAddr, Ifv4Addr};
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::future::pending;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;
use tracing::warn;
use uuid::Uuid;

const MDNS_SERVICE_TYPE: &str = "_clipnet._tcp.local.";
const BEACON_MAGIC: &str = "CLIPNET1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalInterfaceInfo {
    pub name: String,
    pub ip: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub device_id: Uuid,
    pub device_name: String,
    pub os: String,
    pub fingerprint: String,
    pub addrs: Vec<String>,
    pub port: u16,
    pub via: Vec<String>,
    pub last_seen_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryStatus {
    pub enabled: bool,
    pub mdns_active: bool,
    pub udp_active: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UdpBeacon {
    pub magic: String,
    pub device_id: Uuid,
    pub device_name: String,
    pub os: String,
    pub fingerprint: String,
    pub port: u16,
}

impl UdpBeacon {
    pub fn serialize_bytes(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }

    pub fn deserialize_bytes(raw: &[u8]) -> Option<Self> {
        let b: Self = serde_json::from_slice(raw).ok()?;
        if b.magic == BEACON_MAGIC {
            Some(b)
        } else {
            None
        }
    }
}

fn local_ipv4_interfaces() -> Vec<(String, Ifv4Addr)> {
    let mut interfaces: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|iface| match iface.addr {
            IfAddr::V4(addr) if is_discovery_ip(addr.ip) => Some((iface.name, addr)),
            _ => None,
        })
        .collect();
    interfaces.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.ip.cmp(&b.1.ip)));
    interfaces.dedup();
    interfaces
}

fn is_discovery_ip(ip: Ipv4Addr) -> bool {
    !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_unspecified()
        && !ip.is_broadcast()
        && !ip.is_multicast()
}

fn is_docker_interface(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("docker")
        || name.strip_prefix("veth").is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        || name.strip_prefix("br-").is_some_and(|suffix| {
            suffix.len() == 12 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn is_ignored_ip(config: &LanDiscoveryConfig, ip: Ipv4Addr) -> bool {
    config
        .ignored_ipv4_cidrs
        .iter()
        .any(|cidr| cidr.contains(&ip))
}

fn allows_interface(config: &LanDiscoveryConfig, name: &str, ip: Ipv4Addr) -> bool {
    config
        .broadcast_interface
        .as_deref()
        .is_none_or(|selected| selected == name)
        && !(config.ignore_docker_interfaces && is_docker_interface(name))
        && !is_ignored_ip(config, ip)
}

fn allows_peer_ip(
    config: &LanDiscoveryConfig,
    interfaces: &[(String, Ifv4Addr)],
    ip: Ipv4Addr,
) -> bool {
    is_discovery_ip(ip)
        && !is_ignored_ip(config, ip)
        && interfaces.iter().any(|(_, addr)| {
            addr.broadcast != Some(ip)
                && (u32::from(addr.ip) ^ u32::from(ip)) & u32::from(addr.netmask) == 0
        })
}

fn interface_info(name: String, addr: Ifv4Addr) -> LocalInterfaceInfo {
    let lname = name.to_ascii_lowercase();
    let octets = addr.ip.octets();
    let category = if is_docker_interface(&name) {
        "docker"
    } else if lname.contains("tailscale")
        || lname.starts_with("wg")
        || lname.starts_with("zt")
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
    {
        "vpn"
    } else if addr.ip.is_private() {
        "lan"
    } else {
        "other"
    };
    LocalInterfaceInfo {
        name,
        ip: addr.ip.to_string(),
        category: category.to_string(),
    }
}

pub fn list_local_ipv4s() -> Vec<LocalInterfaceInfo> {
    local_ipv4_interfaces()
        .into_iter()
        .map(|(name, addr)| interface_info(name, addr))
        .collect()
}

pub(crate) fn list_discovery_ipv4s(config: &LanDiscoveryConfig) -> Vec<LocalInterfaceInfo> {
    local_ipv4_interfaces()
        .into_iter()
        .filter(|(name, addr)| allows_interface(config, name, addr.ip))
        .map(|(name, addr)| interface_info(name, addr))
        .collect()
}

#[derive(Default)]
struct PeerCache {
    mdns: HashMap<String, DiscoveredPeer>,
    udp: HashMap<(Uuid, SocketAddr), DiscoveredPeer>,
}

impl PeerCache {
    fn list(&self) -> Vec<DiscoveredPeer> {
        let cutoff = Utc::now().timestamp_millis() - 25_000;
        let mut observations: Vec<_> = self
            .udp
            .values()
            .filter(|p| p.last_seen_ms >= cutoff)
            .chain(self.mdns.values())
            .collect();
        // Prefer the actual source of a recent UDP beacon over advertised mDNS addresses.
        observations.sort_by(|a, b| {
            b.via
                .cmp(&a.via)
                .then(b.last_seen_ms.cmp(&a.last_seen_ms))
                .then(a.addrs.cmp(&b.addrs))
        });
        let mut peers: HashMap<_, DiscoveredPeer> = HashMap::new();
        for observation in observations {
            let peer = peers
                .entry(observation.device_id)
                .or_insert_with(|| observation.clone());
            if peer.port != observation.port {
                continue;
            }
            for addr in &observation.addrs {
                if !peer.addrs.contains(addr) {
                    peer.addrs.push(addr.clone());
                }
            }
            for via in &observation.via {
                if !peer.via.contains(via) {
                    peer.via.push(via.clone());
                }
            }
            peer.last_seen_ms = peer.last_seen_ms.max(observation.last_seen_ms);
        }
        let mut peers: Vec<_> = peers.into_values().collect();
        peers.sort_by(|a, b| a.device_name.cmp(&b.device_name));
        peers
    }
}

struct DiscoveryState {
    status: DiscoveryStatus,
    peers: PeerCache,
}

type SharedDiscoveryState = Arc<Mutex<DiscoveryState>>;

struct DiscoveryRun {
    config: LanDiscoveryConfig,
    beacon: UdpBeacon,
    shutdown: watch::Sender<()>,
    task: JoinHandle<()>,
}

pub struct DiscoveryService {
    state: SharedDiscoveryState,
    run: Mutex<Option<DiscoveryRun>>,
}

impl DiscoveryService {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(DiscoveryState {
                status: DiscoveryStatus {
                    enabled: false,
                    mdns_active: false,
                    udp_active: false,
                    detail: "LAN auto-discovery disabled".to_string(),
                },
                peers: PeerCache::default(),
            })),
            run: Mutex::new(None),
        }
    }

    pub async fn start(
        &self,
        identity: &DeviceIdentity,
        listen_port: u16,
        config: &LanDiscoveryConfig,
    ) {
        let beacon = UdpBeacon {
            magic: BEACON_MAGIC.to_string(),
            device_id: identity.device_id,
            device_name: identity.device_name.clone(),
            os: identity.os.clone(),
            fingerprint: identity.fingerprint(),
            port: listen_port,
        };
        let mut run = self.run.lock().await;
        if run
            .as_ref()
            .is_some_and(|r| r.config == *config && r.beacon == beacon && !r.task.is_finished())
        {
            return;
        }
        Self::stop_run(run.take()).await;
        self.reset_state(true, "Starting LAN discovery".to_string())
            .await;

        let (shutdown, rx) = watch::channel(());
        let task = tokio::spawn(run_discovery(
            beacon.clone(),
            config.clone(),
            self.state.clone(),
            rx,
        ));
        *run = Some(DiscoveryRun {
            config: config.clone(),
            beacon,
            shutdown,
            task,
        });
    }

    async fn stop_run(run: Option<DiscoveryRun>) {
        if let Some(run) = run {
            let _ = run.shutdown.send(());
            let _ = run.task.await;
        }
    }

    async fn reset_state(&self, enabled: bool, detail: String) {
        *self.state.lock().await = DiscoveryState {
            status: DiscoveryStatus {
                enabled,
                mdns_active: false,
                udp_active: false,
                detail,
            },
            peers: PeerCache::default(),
        };
    }

    pub async fn listener_failed(&self, error: String) {
        let mut run = self.run.lock().await;
        Self::stop_run(run.take()).await;
        self.reset_state(true, error).await;
    }

    pub async fn stop(&self) {
        let mut run = self.run.lock().await;
        Self::stop_run(run.take()).await;
        self.reset_state(false, "LAN auto-discovery disabled".to_string())
            .await;
    }

    pub async fn list_peers(&self) -> Vec<DiscoveredPeer> {
        self.state.lock().await.peers.list()
    }

    pub async fn status(&self) -> DiscoveryStatus {
        self.state.lock().await.status.clone()
    }
}

impl Default for DiscoveryService {
    fn default() -> Self {
        Self::new()
    }
}

struct MdnsDiscovery {
    daemon: ServiceDaemon,
    events: mdns_sd::Receiver<ServiceEvent>,
    fullname: String,
}

impl MdnsDiscovery {
    fn start(beacon: &UdpBeacon, ips: &[IpAddr]) -> Result<Self, mdns_sd::Error> {
        let id = beacon.device_id.to_string();
        let host_label = format!("clipnet-{}.local.", &id[..8]);
        let name: String = beacon
            .device_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let instance_name = format!("{name}-{}", &id[..6]);
        let props = [
            ("id", id.as_str()),
            ("name", beacon.device_name.as_str()),
            ("os", beacon.os.as_str()),
            ("fp", beacon.fingerprint.as_str()),
            ("ver", "1"),
        ];
        let service = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &instance_name,
            &host_label,
            ips,
            beacon.port,
            &props[..],
        )?;
        let fullname = service.get_fullname().to_string();
        let daemon = ServiceDaemon::new()?;
        let setup = (|| {
            daemon.disable_interface(IfKind::All)?;
            daemon.enable_interface(ips.to_vec())?;
            daemon.register(service)?;
            daemon.browse(MDNS_SERVICE_TYPE)
        })();
        match setup {
            Ok(events) => Ok(Self {
                daemon,
                events,
                fullname,
            }),
            Err(err) => {
                let _ = daemon.shutdown();
                Err(err)
            }
        }
    }

    async fn stop(self) {
        let _ = self.daemon.unregister(&self.fullname);
        if let Ok(stopped) = self.daemon.shutdown() {
            let _ = tokio::time::timeout(Duration::from_secs(1), stopped.recv_async()).await;
        }
    }
}

async fn run_discovery(
    beacon: UdpBeacon,
    config: LanDiscoveryConfig,
    state: SharedDiscoveryState,
    mut shutdown: watch::Receiver<()>,
) {
    let mut interfaces = Vec::new();
    let mut mdns: Option<MdnsDiscovery> = None;
    let mut udp: Option<tokio::net::UdpSocket> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(4));
    let mut buffer = [0u8; 2048];
    let bytes = beacon.serialize_bytes().unwrap_or_default();

    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            _ = tick.tick() => {
                let selected: Vec<_> = local_ipv4_interfaces().into_iter()
                    .filter(|(name, addr)| allows_interface(&config, name, addr.ip))
                    .collect();
                if interfaces != selected {
                    if let Some(old) = mdns.take() {
                        old.stop().await;
                    }
                    interfaces = selected;
                    let mut state = state.lock().await;
                    state.peers.mdns.clear();
                    state.peers.udp.retain(|(_, src), _| match src.ip() {
                        IpAddr::V4(ip) => allows_peer_ip(&config, &interfaces, ip),
                        IpAddr::V6(_) => false,
                    });
                }

                let mut problems = Vec::new();
                if interfaces.is_empty() {
                    problems.push(match &config.broadcast_interface {
                        Some(name) => format!("No eligible IPv4 address on {name}"),
                        None => "No eligible IPv4 interface for LAN discovery".to_string(),
                    });
                    udp = None;
                } else {
                    if mdns.is_none() {
                        let ips: Vec<_> = interfaces.iter().map(|(_, addr)| IpAddr::V4(addr.ip)).collect();
                        match MdnsDiscovery::start(&beacon, &ips) {
                            Ok(service) => mdns = Some(service),
                            Err(error) => problems.push(format!("mDNS startup failed: {error}")),
                        }
                    }
                    if udp.is_none() {
                        match bind_reusable_udp(config.udp_beacon_port) {
                            Ok(socket) => udp = Some(socket),
                            Err(error) => problems.push(format!("UDP discovery bind on :{} failed: {error}", config.udp_beacon_port)),
                        }
                    }
                    for (name, addr) in &interfaces {
                        if let Some(target) = addr.broadcast.filter(|_| addr.prefixlen < 31) {
                            if let Err(error) = send_beacon(addr.ip, target, config.udp_beacon_port, &bytes) {
                                problems.push(format!("UDP broadcast on {name} ({} → {target}) failed: {error}", addr.ip));
                            }
                        }
                    }
                }

                let mut state = state.lock().await;
                state.peers.udp.retain(|_, peer| peer.last_seen_ms >= Utc::now().timestamp_millis() - 25_000);
                state.status.mdns_active = mdns.is_some();
                state.status.udp_active = udp.is_some();
                let detail = if problems.is_empty() {
                    format!("Listening on UDP :{} and mDNS", config.udp_beacon_port)
                } else {
                    problems.join("
        ")
                };
                if !problems.is_empty() && state.status.detail != detail {
                    warn!("{detail}");
                }
                state.status.detail = detail;
            }
            event = async {
                match &mdns {
                    Some(mdns) => mdns.events.recv_async().await.ok(),
                    None => pending().await,
                }
            } => {
                match event {
                    Some(ServiceEvent::ServiceResolved(info)) => {
                        let mut state = state.lock().await;
                        if let Some(peer) = peer_from_mdns(&info, &beacon, &config, &interfaces) {
                            state.peers.mdns.insert(info.get_fullname().to_string(), peer);
                        } else {
                            state.peers.mdns.remove(info.get_fullname());
                        }
                    }
                    Some(ServiceEvent::ServiceRemoved(_, name)) => {
                        state.lock().await.peers.mdns.remove(&name);
                    }
                    Some(_) => {}
                    None => {
                        if let Some(old) = mdns.take() {
                            old.stop().await;
                        }
                        state.lock().await.peers.mdns.clear();
                    }
                }
            }
            packet = async {
                match &udp {
                    Some(socket) => socket.recv_from(&mut buffer).await,
                    None => pending().await,
                }
            } => {
                match packet {
                    Ok((len, src)) => {
                        let IpAddr::V4(ip) = src.ip() else { continue };
                        if !allows_peer_ip(&config, &interfaces, ip) {
                            continue;
                        }
                        if let Some(peer) = UdpBeacon::deserialize_bytes(&buffer[..len]) {
                            if peer.device_id != beacon.device_id && peer.port != 0 {
                                state.lock().await.peers.udp.insert((peer.device_id, SocketAddr::new(src.ip(), peer.port)), DiscoveredPeer {
                                    device_id: peer.device_id,
                                    device_name: peer.device_name,
                                    os: peer.os,
                                    fingerprint: peer.fingerprint,
                                    addrs: vec![ip.to_string()],
                                    port: peer.port,
                                    via: vec!["udp".to_string()],
                                    last_seen_ms: Utc::now().timestamp_millis(),
                                });
                            }
                        }
                    }
                    Err(error) => {
                        warn!("UDP discovery receive failed: {error}");
                        udp = None;
                    }
                }
            }
        }
    }
    if let Some(mdns) = mdns {
        mdns.stop().await;
    }
}

fn peer_from_mdns(
    info: &ServiceInfo,
    beacon: &UdpBeacon,
    config: &LanDiscoveryConfig,
    interfaces: &[(String, Ifv4Addr)],
) -> Option<DiscoveredPeer> {
    let device_id = Uuid::parse_str(info.get_property_val_str("id")?).ok()?;
    if device_id == beacon.device_id || info.get_port() == 0 {
        return None;
    }
    let mut addrs: Vec<_> = info
        .get_addresses_v4()
        .into_iter()
        .filter(|ip| allows_peer_ip(config, interfaces, **ip))
        .map(|ip| ip.to_string())
        .collect();
    addrs.sort_unstable();
    if addrs.is_empty() {
        return None;
    }
    Some(DiscoveredPeer {
        device_id,
        device_name: info
            .get_property_val_str("name")
            .unwrap_or("Unknown")
            .to_string(),
        os: info
            .get_property_val_str("os")
            .unwrap_or("unknown")
            .to_string(),
        fingerprint: info
            .get_property_val_str("fp")
            .unwrap_or_default()
            .to_string(),
        addrs,
        port: info.get_port(),
        via: vec!["mdns".to_string()],
        last_seen_ms: Utc::now().timestamp_millis(),
    })
}

fn send_beacon(ip: Ipv4Addr, target: Ipv4Addr, port: u16, bytes: &[u8]) -> std::io::Result<()> {
    let socket = UdpSocket::bind((ip, 0))?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    socket.send_to(bytes, (target, port))?;
    Ok(())
}

fn bind_reusable_udp(port: u16) -> std::io::Result<tokio::net::UdpSocket> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sock.set_reuse_address(true)?;
    #[cfg(unix)]
    sock.set_reuse_port(true)?;
    sock.set_nonblocking(true)?;
    sock.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    tokio::net::UdpSocket::from_std(sock.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_filters_docker_and_can_select_an_interface() {
        let mut config: LanDiscoveryConfig =
            serde_json::from_str(r#"{"enabled":true,"listen_port":48215,"udp_beacon_port":48216}"#)
                .unwrap();
        let lan = Ipv4Addr::new(192, 168, 102, 53);
        let docker = Ipv4Addr::new(172, 22, 0, 1);
        let custom_bridge = Ipv4Addr::new(192, 168, 0, 1);
        assert!(allows_interface(&config, "eth0", lan));
        assert!(allows_interface(&config, "vEthernet (LAN)", lan));
        assert!(!allows_interface(&config, "eth1", docker));
        assert!(!allows_interface(&config, "br-6f23c515c6ee", custom_bridge));

        config.broadcast_interface = Some("eth1".to_string());
        assert!(!allows_interface(&config, "eth0", lan));
        assert!(!allows_interface(&config, "eth1", docker));
        config.ignored_ipv4_cidrs.clear();
        assert!(allows_interface(&config, "eth1", docker));

        config.broadcast_interface = Some("br-6f23c515c6ee".to_string());
        config.ignore_docker_interfaces = false;
        assert!(allows_interface(&config, "br-6f23c515c6ee", custom_bridge));
    }

    #[test]
    fn discovery_prefers_recent_udp_and_drops_expired_addresses() {
        let id = Uuid::new_v4();
        let now = Utc::now().timestamp_millis();
        let mut cache = PeerCache::default();
        let peer = DiscoveredPeer {
            device_id: id,
            device_name: "Peer".to_string(),
            os: "linux".to_string(),
            fingerprint: String::new(),
            addrs: vec!["192.168.1.10".to_string()],
            port: 48215,
            via: vec!["udp".to_string()],
            last_seen_ms: now - 26_000,
        };
        cache
            .udp
            .insert((id, "192.168.1.10:48215".parse().unwrap()), peer.clone());
        cache.mdns.insert(
            "peer".to_string(),
            DiscoveredPeer {
                via: vec!["mdns".to_string()],
                addrs: vec!["192.168.1.12".to_string()],
                last_seen_ms: now,
                ..peer.clone()
            },
        );
        cache.udp.insert(
            (id, "192.168.1.11:48217".parse().unwrap()),
            DiscoveredPeer {
                addrs: vec!["192.168.1.11".to_string()],
                port: 48217,
                last_seen_ms: now,
                ..peer
            },
        );
        assert_eq!(cache.list()[0].addrs, ["192.168.1.11"]);
        assert_eq!(cache.list()[0].port, 48217);
        cache
            .udp
            .remove(&(id, "192.168.1.11:48217".parse().unwrap()));
        assert_eq!(cache.list()[0].addrs, ["192.168.1.12"]);
    }

    #[test]
    fn udp_beacon_roundtrip_and_magic_check() {
        let beacon = UdpBeacon {
            magic: BEACON_MAGIC.to_string(),
            device_id: Uuid::new_v4(),
            device_name: "TestUbuntu".to_string(),
            os: "ubuntu".to_string(),
            fingerprint: "AA11:BB22:CC33:DD44".to_string(),
            port: 48215,
        };
        let bytes = beacon.serialize_bytes().unwrap();
        let decoded = UdpBeacon::deserialize_bytes(&bytes).unwrap();
        assert_eq!(decoded.device_id, beacon.device_id);
        assert_eq!(decoded.port, 48215);

        let bad = UdpBeacon::deserialize_bytes(br#"{"magic":"WRONG"}"#);
        assert!(bad.is_none());
    }
}
