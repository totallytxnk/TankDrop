//! Wire schema types for discovery and TLS framing.

use serde::{Deserialize, Serialize};

use crate::manifest::Manifest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub protocol_version: u32,
    pub cert_fingerprint: String,
    /// Informational only — never trusted for access decisions.
    pub device_name: String,
    pub supports_clipboard: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireMsg {
    Hello(Hello),
    Manifest(Manifest),
    Chunk {
        session_id: String,
        index: u64,
        data: Vec<u8>,
    },
    Ack {
        session_id: String,
        index: u64,
    },
    Done {
        session_id: String,
    },
    Error {
        code: u16,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_serializes() {
        let h = Hello {
            protocol_version: 1,
            cert_fingerprint: "fp".into(),
            device_name: "dev".into(),
            supports_clipboard: false,
        };
        let s = serde_json::to_string(&h).unwrap();
        assert!(s.contains("\"fp\""));
    }
}
