//! Atomic `.part` file naming and rename semantics.
//!
//! Transfers write to `<name>.part.<session-id>` and atomically rename to
//! the final name only after SHA-256 verification. Long-path prefixes are
//! applied on Windows.

use std::path::{Path, PathBuf};

const PART_SUFFIX: &str = ".part";

/// Build the staging path for a transfer: `<final>.part.<session-id>`.
pub fn part_path(final_path: &Path, session_id: &str) -> PathBuf {
    let file_name = final_path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut p = final_path.to_path_buf();
    p.set_file_name(format!("{file_name}{PART_SUFFIX}.{session_id}"));
    p
}

/// Windows long-path prefix for paths exceeding MAX_PATH.
pub fn long_path_prefix(path: &str) -> String {
    if path.starts_with(r"\\?\") {
        return path.to_string();
    }
    if path.starts_with(r"\\") {
        // UNC long-path form
        let rest = path.strip_prefix(r"\\").unwrap_or(path);
        return format!(r"\\?\UNC{}", rest);
    }
    format!(r"\\?\{path}")
}

/// Recover the intended final path from a `.part.<session>` staging path.
pub fn final_from_part(part_path: &Path) -> Option<PathBuf> {
    let file_name = part_path.file_name()?.to_string_lossy().to_string();
    // strip `.<session-id>`
    let (base_with_part, _session) = file_name.rsplit_once('.')?;
    // strip `.part`
    let base = base_with_part.strip_suffix(PART_SUFFIX)?;
    let mut p = part_path.to_path_buf();
    p.set_file_name(base);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn part_path_uses_session_suffix() {
        let final_path = PathBuf::from(r"C:\TankDrop\Incoming\photo.jpg");
        let p = part_path(&final_path, "sess-123");
        assert_eq!(
            p.file_name().unwrap().to_string_lossy(),
            "photo.jpg.part.sess-123"
        );
        assert_eq!(p.parent().unwrap(), PathBuf::from(r"C:\TankDrop\Incoming"));
    }

    #[test]
    fn long_path_prefix_applied_on_windows_style() {
        assert_eq!(
            long_path_prefix(r"C:\TankDrop\file.bin"),
            r"\\?\C:\TankDrop\file.bin"
        );
        assert_eq!(long_path_prefix(r"\\?\C:\already"), r"\\?\C:\already");
    }

    #[test]
    fn final_from_part_roundtrip() {
        let part = part_path(&PathBuf::from("/tmp/photo.jpg"), "sess-9");
        let recovered = final_from_part(&part).unwrap();
        assert_eq!(recovered, PathBuf::from("/tmp/photo.jpg"));
    }
}
