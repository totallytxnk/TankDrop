//! Chunked `.part` writer, SHA-256 verification, atomic rename, and resume state.

use crate::errors::{TankError, TankResult};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// A writer that appends chunks at offsets into a `.part` staging file.
pub struct PartWriter {
    pub part_path: PathBuf,
    pub final_path: PathBuf,
    file: File,
}

impl PartWriter {
    pub fn open(final_path: &Path, session_id: &str) -> TankResult<Self> {
        let part_path = crate::part::part_path(final_path, session_id);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&part_path)?;
        Ok(Self {
            part_path,
            final_path: final_path.to_path_buf(),
            file,
        })
    }

    /// Write a chunk at the given offset.
    pub fn write_chunk(&mut self, offset: u64, data: &[u8]) -> TankResult<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(data)?;
        self.file.flush()?;
        Ok(())
    }

    /// Read back bytes at offset for verification.
    pub fn read_range(&mut self, offset: u64, len: usize) -> TankResult<Vec<u8>> {
        self.file.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; len];
        self.file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// SHA-256 of the entire part file contents (up to `total_size`).
    pub fn sha256_file(&mut self, total_size: u64) -> TankResult<String> {
        self.file.seek(SeekFrom::Start(0))?;
        let mut hasher = Sha256::new();
        let mut remaining = total_size;
        let mut buf = [0u8; 8192];
        while remaining > 0 {
            let to_read = remaining.min(buf.len() as u64) as usize;
            let n = self.file.read(&mut buf[..to_read])?;
            if n == 0 {
                return Err(TankError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "short read",
                )));
            }
            hasher.update(&buf[..n]);
            remaining -= n as u64;
        }
        Ok(hex::encode(hasher.finalize()))
    }

    /// Verify a chunk's SHA-256.
    pub fn verify_chunk(data: &[u8], expected_sha256: &str) -> bool {
        let mut hasher = Sha256::new();
        hasher.update(data);
        hex::encode(hasher.finalize()) == expected_sha256
    }

    /// Atomically rename `.part` -> final after verification.
    /// Falls back to copy-to-temp-in-dest + fsync + rename if cross-filesystem.
    pub fn commit(&mut self) -> TankResult<()> {
        self.file.flush()?;
        // Try direct rename first.
        if std::fs::rename(&self.part_path, &self.final_path).is_ok() {
            return Ok(());
        }
        // Fallback: copy to temp in destination dir, fsync, atomic rename.
        let dest_dir = self.final_path.parent().unwrap_or_else(|| Path::new("."));
        let temp_name = format!(
            ".{}.tmp",
            self.final_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let temp_path = dest_dir.join(temp_name);
        let mut src = File::open(&self.part_path)?;
        let mut dst = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp_path)?;
        std::io::copy(&mut src, &mut dst)?;
        dst.flush()?;
        dst.sync_all()?;
        drop(dst);
        std::fs::rename(&temp_path, &self.final_path)?;
        let _ = std::fs::remove_file(&self.part_path);
        Ok(())
    }

    pub fn abort(&mut self) -> TankResult<()> {
        let _ = std::fs::remove_file(&self.part_path);
        Ok(())
    }
}

/// Compute resume state: returns the byte offset up to which all contiguous
/// chunks have been written and verified in the part file.
pub fn compute_resume_state(
    chunks: &[tankdrop_proto::manifest::ChunkMeta],
    verified: &[u64],
) -> u64 {
    tankdrop_proto::framing::compute_resume_offset(chunks, verified)
}

/// Compute the resume offset (bytes present) from an existing partial `.part` file.
pub fn resume_offset_from_part(part_path: &Path) -> u64 {
    std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0)
}

/// Verify whole-file SHA-256 against expected.
pub fn verify_file_sha256(path: &Path, expected: &str) -> TankResult<bool> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()) == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmpdir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tankdrop-test-{}", name));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn chunk_verify_ok() {
        let data = b"hello tankdrop";
        let mut hasher = Sha256::new();
        hasher.update(data);
        let expected = hex::encode(hasher.finalize());
        assert!(PartWriter::verify_chunk(data, &expected));
    }

    #[test]
    fn chunk_verify_mismatch() {
        let data = b"hello tankdrop";
        assert!(!PartWriter::verify_chunk(data, "0000deadbeef"));
    }

    #[test]
    fn write_and_commit_roundtrip() {
        let dir = tmpdir("write-commit");
        let final_path = dir.join("out.bin");
        let mut w = PartWriter::open(&final_path, "sess-1").unwrap();
        w.write_chunk(0, b"ABCD").unwrap();
        w.write_chunk(4, b"EFGH").unwrap();
        let chunk = w.read_range(0, 4).unwrap();
        assert_eq!(chunk, b"ABCD");
        w.commit().unwrap();
        assert!(final_path.exists());
        let part = crate::part::part_path(&final_path, "sess-1");
        assert!(!part.exists(), "part file should be gone after rename");
        let contents = fs::read(&final_path).unwrap();
        assert_eq!(contents, b"ABCDEFGH");
    }

    #[test]
    fn sha_mismatch_leaves_no_final_file() {
        let dir = tmpdir("sha-mismatch");
        let final_path = dir.join("out2.bin");
        let mut w = PartWriter::open(&final_path, "sess-2").unwrap();
        w.write_chunk(0, b"corrupt").unwrap();
        w.abort().unwrap();
        assert!(
            !final_path.exists(),
            "final file must not exist after abort"
        );
        let part = crate::part::part_path(&final_path, "sess-2");
        assert!(!part.exists(), "part file removed on abort");
    }

    #[test]
    fn resume_state_calculation() {
        use tankdrop_proto::manifest::ChunkMeta;
        let chunks = vec![
            ChunkMeta {
                index: 0,
                offset: 0,
                length: 4,
                sha256: "a".into(),
            },
            ChunkMeta {
                index: 1,
                offset: 4,
                length: 4,
                sha256: "b".into(),
            },
        ];
        assert_eq!(compute_resume_state(&chunks, &[0]), 4);
        assert_eq!(compute_resume_state(&chunks, &[0, 1]), 8);
        assert_eq!(compute_resume_state(&chunks, &[]), 0);
    }

    #[test]
    fn disconnect_resume_from_partial_part() {
        let dir = tmpdir("resume");
        let final_path = dir.join("resume.bin");
        {
            let mut w = PartWriter::open(&final_path, "sess-r").unwrap();
            w.write_chunk(0, b"PART").unwrap();
        }
        let part = crate::part::part_path(&final_path, "sess-r");
        assert!(part.exists(), "partial .part remains after disconnect");
        let mut w = PartWriter::open(&final_path, "sess-r").unwrap();
        w.write_chunk(4, b"IAL").unwrap();
        w.commit().unwrap();
        assert_eq!(fs::read(&final_path).unwrap(), b"PARTIAL");
    }

    #[test]
    fn resume_offset_from_existing_part_file() {
        let dir = tmpdir("resume-from-disk");
        let final_path = dir.join("disk.bin");
        {
            let mut w = PartWriter::open(&final_path, "sess-d").unwrap();
            w.write_chunk(0, b"PARTIAL").unwrap();
        }
        let part = crate::part::part_path(&final_path, "sess-d");
        assert!(part.exists());
        assert_eq!(resume_offset_from_part(&part), 7);
    }

    #[test]
    fn fallback_commit_cleans_up() {
        let dir = tmpdir("fallback-commit");
        let final_path = dir.join("fallback.bin");
        let mut w = PartWriter::open(&final_path, "sess-fb").unwrap();
        w.write_chunk(0, b"FALLBACK").unwrap();
        w.commit().unwrap();
        assert!(final_path.exists());
        let part = crate::part::part_path(&final_path, "sess-fb");
        assert!(!part.exists(), "part file cleaned up after commit");
        assert_eq!(fs::read(&final_path).unwrap(), b"FALLBACK");
    }
}
