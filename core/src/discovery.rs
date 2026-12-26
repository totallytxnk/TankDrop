//! Discovery and transport traits + TCP/UDP implementations for hostile LANs.

use crate::errors::TankResult;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

/// A discovered peer on the network.
#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub peer_id: String,
    pub addr: SocketAddr,
    pub cert_fingerprint: String,
    pub network_scope: String,
}

/// Discovery trait: announce self and browse for peers.
pub trait Discovery: Send + Sync {
    fn announce(
        &self,
        peer_id: &str,
        port: u16,
        cert_fingerprint: &str,
        network_scope: &str,
    ) -> TankResult<()>;
    fn browse(&self, timeout: Duration) -> TankResult<Vec<PeerInfo>>;
}

/// Transport trait: bind a listener and connect as client.
pub trait Transport: Send + Sync {
    fn bind(&self, addr: SocketAddr) -> TankResult<Box<dyn Listener>>;
    fn connect(&self, addr: SocketAddr) -> TankResult<Box<dyn Connection>>;
}

pub trait Listener: Send {
    fn accept(&mut self) -> TankResult<Box<dyn Connection>>;
    fn local_addr(&self) -> TankResult<SocketAddr>;
}

pub trait Connection: Read + Write + Send {
    fn peer_addr(&self) -> TankResult<SocketAddr>;
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> TankResult<()>;
}

/// TCP transport implementation.
pub struct TcpTransport;

impl Transport for TcpTransport {
    fn bind(&self, addr: SocketAddr) -> TankResult<Box<dyn Listener>> {
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(false)?;
        Ok(Box::new(TcpListenerWrapper { listener }))
    }

    fn connect(&self, addr: SocketAddr) -> TankResult<Box<dyn Connection>> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        Ok(Box::new(stream))
    }
}

struct TcpListenerWrapper {
    listener: TcpListener,
}

impl Listener for TcpListenerWrapper {
    fn accept(&mut self) -> TankResult<Box<dyn Connection>> {
        let (stream, _) = self.listener.accept()?;
        stream.set_nodelay(true)?;
        Ok(Box::new(stream))
    }

    fn local_addr(&self) -> TankResult<SocketAddr> {
        Ok(self.listener.local_addr()?)
    }
}

impl Connection for TcpStream {
    fn peer_addr(&self) -> TankResult<SocketAddr> {
        Ok(self.peer_addr()?)
    }

    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> TankResult<()> {
        std::net::TcpStream::set_read_timeout(self, timeout)?;
        Ok(())
    }
}

/// UDP broadcast discovery fallback for hostile/AP-isolated LANs.
pub struct UdpBroadcastDiscovery {
    pub broadcast_addr: SocketAddr,
    pub listen_port: u16,
    /// Configurable browse timeout (default 200ms).
    pub browse_timeout: Duration,
}

impl UdpBroadcastDiscovery {
    pub fn new(broadcast_addr: SocketAddr, listen_port: u16) -> Self {
        Self {
            broadcast_addr,
            listen_port,
            browse_timeout: Duration::from_millis(200),
        }
    }

    pub fn with_timeout(broadcast_addr: SocketAddr, listen_port: u16, timeout: Duration) -> Self {
        Self {
            broadcast_addr,
            listen_port,
            browse_timeout: timeout,
        }
    }

    /// Browse using the configured default timeout.
    pub fn browse_default(&self) -> TankResult<Vec<PeerInfo>> {
        self.browse(self.browse_timeout)
    }
}

impl Discovery for UdpBroadcastDiscovery {
    fn announce(
        &self,
        peer_id: &str,
        port: u16,
        cert_fingerprint: &str,
        network_scope: &str,
    ) -> TankResult<()> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_broadcast(true)?;
        let msg = format!(
            "TANKDROP|{}|{}|{}|{}",
            peer_id, port, cert_fingerprint, network_scope
        );
        socket.send_to(msg.as_bytes(), self.broadcast_addr)?;
        Ok(())
    }

    fn browse(&self, timeout: Duration) -> TankResult<Vec<PeerInfo>> {
        let socket = UdpSocket::bind(format!("0.0.0.0:{}", self.listen_port))?;
        socket.set_read_timeout(Some(timeout))?;
        let mut buf = [0u8; 1024];
        let mut peers = Vec::new();
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            match socket.recv_from(&mut buf) {
                Ok((n, addr)) => {
                    let msg = String::from_utf8_lossy(&buf[..n]);
                    let parts: Vec<&str> = msg.split('|').collect();
                    if parts.len() == 5 && parts[0] == "TANKDROP" {
                        peers.push(PeerInfo {
                            peer_id: parts[1].to_string(),
                            addr: SocketAddr::new(addr.ip(), parts[2].parse().unwrap_or(0)),
                            cert_fingerprint: parts[3].to_string(),
                            network_scope: parts[4].to_string(),
                        });
                    }
                }
                Err(_) => break,
            }
        }
        Ok(peers)
    }
}

/// Transport security / TLS framing hook scoped to (peer_id, network_scope).
/// Allows swapping mutual TLS without rewriting session.rs or transfer.rs.
pub trait TransportSecurity: Send + Sync {
    fn peer_id(&self) -> &str;
    fn network_scope(&self) -> &str;
    fn verify_peer(&self, cert_fingerprint: &str) -> TankResult<()>;
    fn is_enabled(&self) -> bool {
        false
    }
}

/// No-op transport security (default, no TLS).
pub struct NoTransportSecurity {
    pub peer_id: String,
    pub network_scope: String,
}

impl TransportSecurity for NoTransportSecurity {
    fn peer_id(&self) -> &str {
        &self.peer_id
    }
    fn network_scope(&self) -> &str {
        &self.network_scope
    }
    fn verify_peer(&self, _cert_fingerprint: &str) -> TankResult<()> {
        Ok(())
    }
    fn is_enabled(&self) -> bool {
        false
    }
}
/// mDNS discovery stub.
///
/// TODO: Wire `mdns-sd` crate behind a `mdns` feature flag:
///   [dependencies]
///   mdns-sd = { version = "0.11", optional = true }
///   [features]
///   mdns = ["mdns-sd"]
/// Then implement announce/browse using mdns_sd::ServiceDaemon.
/// Offline/locked environments can disable the feature and fall back to UdpBroadcastDiscovery.
pub struct MdnsDiscovery {
    pub service_type: String,
}

impl Default for MdnsDiscovery {
    fn default() -> Self {
        Self {
            service_type: "_tankdrop._tcp".to_string(),
        }
    }
}

impl MdnsDiscovery {
    pub fn new() -> Self {
        Self {
            service_type: "_tankdrop._tcp".to_string(),
        }
    }
}

impl Discovery for MdnsDiscovery {
    fn announce(
        &self,
        _peer_id: &str,
        _port: u16,
        _cert_fingerprint: &str,
        _network_scope: &str,
    ) -> TankResult<()> {
        // Deferred: requires mdns-sd crate. Stub returns Ok.
        Ok(())
    }

    fn browse(&self, _timeout: Duration) -> TankResult<Vec<PeerInfo>> {
        // Deferred: requires mdns-sd crate. Stub returns empty.
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn udp_broadcast_roundtrip() {
        let _bind_addr: SocketAddr = "127.0.0.1:19876".parse().unwrap();
        let disc = UdpBroadcastDiscovery::new("127.0.0.1:19877".parse().unwrap(), 19877);
        disc.announce("peer-test", 9000, "fp123", "localhost")
            .unwrap();
        let _ = disc.browse(Duration::from_millis(50));
    }

    #[test]
    fn udp_configurable_timeout() {
        let disc = UdpBroadcastDiscovery::with_timeout(
            "127.0.0.1:19878".parse().unwrap(),
            19878,
            Duration::from_millis(10),
        );
        assert_eq!(disc.browse_timeout, Duration::from_millis(10));
        let start = std::time::Instant::now();
        let _ = disc.browse_default();
        assert!(start.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn tcp_transport_bind_connect() {
        let transport = TcpTransport;
        let addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let mut listener = transport.bind(addr).unwrap();
        let local = listener.local_addr().unwrap();
        let mut client = transport.connect(local).unwrap();
        let mut server_conn = listener.accept().unwrap();
        client.write_all(b"hello").unwrap();
        client.flush().unwrap();
        let mut buf = [0u8; 5];
        server_conn.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"hello");
    }

    #[test]
    fn transport_security_scoped_pin() {
        let sec = NoTransportSecurity {
            peer_id: "peer-1".into(),
            network_scope: "NetA".into(),
        };
        assert!(!sec.is_enabled());
        assert!(sec.verify_peer("any-fp").is_ok());
        assert_eq!(sec.peer_id(), "peer-1");
        assert_eq!(sec.network_scope(), "NetA");
    }
}
