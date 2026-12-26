//! Chunked transfer framing, manifest negotiation, and resume offsets.

use serde::{Deserialize, Serialize};

use crate::manifest::{ChunkMeta, Manifest};

/// A single chunk frame sent over the wire.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkFrame {
    pub session_id: String,
    pub index: u64,
    pub offset: u64,
    pub length: u64,
    /// SHA-256 of this chunk's payload (hex).
    pub sha256: String,
    /// Raw chunk bytes (binary payload; serialized as base64 in JSON form).
    #[serde(with = "base64_bytes")]
    pub data: Vec<u8>,
}

mod base64_bytes {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(data: &[u8], s: S) -> Result<S::Ok, S::Error> {
        STANDARD.encode(data).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(&s).map_err(serde::de::Error::custom)
    }
}

/// Request to resume a transfer from a given offset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeRequest {
    pub session_id: String,
    pub path: String,
    /// Byte offset already received and verified.
    pub resume_offset: u64,
    /// Indices of chunks already verified.
    pub verified_chunks: Vec<u64>,
}

/// Response indicating which chunks to (re)send.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeResponse {
    pub session_id: String,
    pub path: String,
    /// Chunks the receiver still needs.
    pub missing_chunks: Vec<u64>,
    /// Confirmed resume offset.
    pub resume_offset: u64,
}

/// Control messages for manifest negotiation + transfer lifecycle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransferControl {
    ManifestOffer(Manifest),
    ManifestAccept { session_id: String },
    ManifestReject { session_id: String, reason: String },
    ResumeRequest(ResumeRequest),
    ResumeResponse(ResumeResponse),
    ChunkAck { session_id: String, index: u64 },
    TransferComplete { session_id: String },
    TransferAbort { session_id: String, reason: String },
}

/// Compute resume state: given total size and a set of verified chunk indices,
/// return the byte offset up to which all chunks are contiguous and verified.
pub fn compute_resume_offset(chunks: &[ChunkMeta], verified: &[u64]) -> u64 {
    let verified_set: std::collections::HashSet<u64> = verified.iter().copied().collect();
    let mut offset = 0u64;
    for c in chunks {
        if verified_set.contains(&c.index) {
            offset = c.offset.saturating_add(c.length);
        } else {
            break;
        }
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks() -> Vec<ChunkMeta> {
        vec![
            ChunkMeta {
                index: 0,
                offset: 0,
                length: 100,
                sha256: "a".into(),
            },
            ChunkMeta {
                index: 1,
                offset: 100,
                length: 100,
                sha256: "b".into(),
            },
            ChunkMeta {
                index: 2,
                offset: 200,
                length: 50,
                sha256: "c".into(),
            },
        ]
    }

    #[test]
    fn resume_offset_contiguous() {
        let c = chunks();
        assert_eq!(compute_resume_offset(&c, &[0, 1]), 200);
    }

    #[test]
    fn resume_offset_stops_at_gap() {
        let c = chunks();
        assert_eq!(compute_resume_offset(&c, &[0, 2]), 100);
    }

    #[test]
    fn resume_offset_none_verified() {
        let c = chunks();
        assert_eq!(compute_resume_offset(&c, &[]), 0);
    }

    #[test]
    fn resume_offset_all_verified() {
        let c = chunks();
        assert_eq!(compute_resume_offset(&c, &[0, 1, 2]), 250);
    }

    #[test]
    fn chunk_frame_roundtrip() {
        let frame = ChunkFrame {
            session_id: "s1".into(),
            index: 0,
            offset: 0,
            length: 4,
            sha256: "abcd".into(),
            data: vec![1, 2, 3, 4],
        };
        let json = serde_json::to_string(&frame).unwrap();
        let back: ChunkFrame = serde_json::from_str(&json).unwrap();
        assert_eq!(back.data, vec![1, 2, 3, 4]);
        assert_eq!(back.index, 0);
    }
}
