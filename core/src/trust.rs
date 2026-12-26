//! Scoped auto-accept trust keys and invariants.
//!
//! Trust is derived from cert fingerprint pinning + network / SSID / hotspot
//! scoping + explicit opt-in. Raw device names are never trusted.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A scoped auto-accept trust key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrustKey {
    /// SHA-256 of the peer leaf certificate (hex-encoded).
    pub cert_fingerprint: String,
    /// Bound SSID (`None` = any SSID within hotspot scope).
    pub ssid: Option<String>,
    /// Bound BSSID (AP MAC) when scoping to a specific access point.
    pub bssid: Option<String>,
    /// Interface name this trust is bound to (e.g. `wlan0`, `ap0`).
    pub interface: Option<String>,
    /// Whether clipboard sync is explicitly opted in for this peer.
    pub clipboard_opt_in: bool,
}

impl TrustKey {
    /// Check whether an observed peer matches this scoped trust key.
    pub fn matches(&self, observed: &ObservedPeer) -> bool {
        if self.cert_fingerprint != observed.cert_fingerprint {
            return false;
        }
        if let Some(ref s) = self.ssid {
            if observed.ssid.as_deref() != Some(s.as_str()) {
                return false;
            }
        }
        if let Some(ref b) = self.bssid {
            if observed.bssid.as_deref() != Some(b.as_str()) {
                return false;
            }
        }
        if let Some(ref i) = self.interface {
            if observed.interface.as_deref() != Some(i.as_str()) {
                return false;
            }
        }
        true
    }
}

/// Peer observed on the network during discovery / handshake.
#[derive(Debug, Clone)]
pub struct ObservedPeer {
    pub cert_fingerprint: String,
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub interface: Option<String>,
    /// Informational only — never used for trust decisions (spoofable).
    pub device_name: String,
}

/// Trust store holding accepted scoped keys.
#[derive(Default)]
pub struct TrustStore {
    keys: HashSet<TrustKey>,
}

impl TrustStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: TrustKey) {
        self.keys.insert(key);
    }

    /// Auto-accept only within scope. Spoofed peers (fingerprint / scope
    /// mismatch) are rejected.
    pub fn is_auto_accepted(&self, observed: &ObservedPeer) -> bool {
        self.keys.iter().any(|k| k.matches(observed))
    }

    /// Clipboard sync requires explicit opt-in per scoped trust key.
    pub fn clipboard_opted_in(&self, observed: &ObservedPeer) -> bool {
        self.keys
            .iter()
            .any(|k| k.matches(observed) && k.clipboard_opt_in)
    }
}

/// A pinned peer record scoped to a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinRecord {
    pub peer_id: String,
    pub cert_fingerprint: String,
    pub network_scope: String,
}

/// Pin store keyed by (peer_id, network_scope).
#[derive(Default, Clone)]
pub struct PinStore {
    pins: std::collections::HashMap<(String, String), PinRecord>,
}

impl PinStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pin(&mut self, record: PinRecord) {
        self.pins.insert(
            (record.peer_id.clone(), record.network_scope.clone()),
            record,
        );
    }

    pub fn verify(
        &self,
        peer_id: &str,
        network_scope: &str,
        cert_fingerprint: &str,
    ) -> crate::errors::TankResult<()> {
        match self
            .pins
            .get(&(peer_id.to_string(), network_scope.to_string()))
        {
            Some(rec) => {
                if rec.cert_fingerprint != cert_fingerprint {
                    return Err(crate::errors::TankError::CertFingerprintMismatch);
                }
                if rec.network_scope != network_scope {
                    return Err(crate::errors::TankError::TrustScopeMismatch);
                }
                Ok(())
            }
            None => Err(crate::errors::TankError::TrustScopeMismatch),
        }
    }

    pub fn is_pinned(&self, peer_id: &str, network_scope: &str) -> bool {
        self.pins
            .contains_key(&(peer_id.to_string(), network_scope.to_string()))
    }

    pub fn remove(&mut self, peer_id: &str, network_scope: &str) {
        self.pins
            .remove(&(peer_id.to_string(), network_scope.to_string()));
    }
}

#[cfg(test)]
mod pin_tests {
    use super::*;

    #[test]
    fn pin_and_verify_ok() {
        let mut store = PinStore::new();
        store.pin(PinRecord {
            peer_id: "peer-1".into(),
            cert_fingerprint: "fp-abc".into(),
            network_scope: "TankNet:wlan0".into(),
        });
        assert!(store.verify("peer-1", "TankNet:wlan0", "fp-abc").is_ok());
    }

    #[test]
    fn cross_network_pin_rejected() {
        let mut store = PinStore::new();
        store.pin(PinRecord {
            peer_id: "peer-1".into(),
            cert_fingerprint: "fp-abc".into(),
            network_scope: "TankNet:wlan0".into(),
        });
        let r = store.verify("peer-1", "OtherNet:ap0", "fp-abc");
        assert!(r.is_err());
    }

    #[test]
    fn fingerprint_mismatch_rejected() {
        let mut store = PinStore::new();
        store.pin(PinRecord {
            peer_id: "peer-1".into(),
            cert_fingerprint: "fp-abc".into(),
            network_scope: "TankNet:wlan0".into(),
        });
        let r = store.verify("peer-1", "TankNet:wlan0", "fp-evil");
        assert!(r.is_err());
    }

    #[test]
    fn unpinned_peer_rejected() {
        let store = PinStore::new();
        let r = store.verify("peer-x", "TankNet:wlan0", "fp-abc");
        assert!(r.is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(fp: &str, ssid: &str, iface: &str) -> ObservedPeer {
        ObservedPeer {
            cert_fingerprint: fp.to_string(),
            ssid: Some(ssid.to_string()),
            bssid: None,
            interface: Some(iface.to_string()),
            device_name: "spoofed-name".to_string(),
        }
    }

    #[test]
    fn auto_accept_within_scope() {
        let mut store = TrustStore::new();
        store.insert(TrustKey {
            cert_fingerprint: "abc".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            clipboard_opt_in: false,
        });
        let p = peer("abc", "TankNet", "wlan0");
        assert!(store.is_auto_accepted(&p));
    }

    #[test]
    fn spoofed_name_never_trusted() {
        let mut store = TrustStore::new();
        store.insert(TrustKey {
            cert_fingerprint: "abc".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            clipboard_opt_in: false,
        });
        // Different fingerprint but same friendly name — must be rejected.
        let p = ObservedPeer {
            cert_fingerprint: "evil".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            device_name: "spoofed-name".to_string(),
        };
        assert!(!store.is_auto_accepted(&p));
    }

    #[test]
    fn scope_mismatch_rejected() {
        let mut store = TrustStore::new();
        store.insert(TrustKey {
            cert_fingerprint: "abc".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            clipboard_opt_in: false,
        });
        // Same fingerprint, wrong interface (ap0 vs wlan0 flip) — rejected.
        let p = peer("abc", "TankNet", "ap0");
        assert!(!store.is_auto_accepted(&p));
    }

    #[test]
    fn clipboard_requires_opt_in() {
        let mut store = TrustStore::new();
        store.insert(TrustKey {
            cert_fingerprint: "abc".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            clipboard_opt_in: false,
        });
        let p = peer("abc", "TankNet", "wlan0");
        assert!(!store.clipboard_opted_in(&p));

        let mut store2 = TrustStore::new();
        store2.insert(TrustKey {
            cert_fingerprint: "abc".to_string(),
            ssid: Some("TankNet".to_string()),
            bssid: None,
            interface: Some("wlan0".to_string()),
            clipboard_opt_in: true,
        });
        assert!(store2.clipboard_opted_in(&p));
    }
}
