//! Folder manifest negotiation schema.
//!
//! A manifest lists relative paths, sizes, mtimes, and per-chunk resume
//! offsets. Nothing is zipped in memory.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub root_name: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Relative path, forward-slash separated.
    pub path: String,
    pub size: u64,
    pub mtime_secs: u64,
    pub sha256: Option<String>, // hex; set after verification
    pub chunks: Vec<ChunkMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkMeta {
    pub index: u64,
    pub offset: u64,
    pub length: u64,
    pub sha256: String, // hex
}

impl Manifest {
    pub fn empty(root_name: impl Into<String>) -> Self {
        Self {
            version: 1,
            root_name: root_name.into(),
            file_count: 0,
            total_bytes: 0,
            entries: vec![],
        }
    }
}
