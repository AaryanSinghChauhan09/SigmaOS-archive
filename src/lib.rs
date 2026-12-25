//! SigmaOS-archive — tar/zip archive engine.
//!
//! Format detection by magic bytes + extension, create/list/extract for
//! `.tar`, `.tar.gz`/`.tgz`, and `.zip`, with zip-slip path sanitisation on
//! extraction for both families.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod tar;
pub mod zip;

use std::path::{Component, Path, PathBuf};

/// Errors raised by archive operations.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ArchiveError {
    /// I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// Unsupported or undetectable archive format.
    #[error("unsupported archive format: {0}")]
    UnsupportedFormat(String),
    /// Archive is corrupt or truncated.
    #[error("corrupt archive: {0}")]
    Corrupt(String),
    /// An entry path would escape the extraction root.
    #[error("unsafe entry path rejected: {0}")]
    UnsafePath(String),
    /// Compression/backend failure.
    #[error("codec error: {0}")]
    Codec(String),
}

/// Supported archive formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Plain tar.
    Tar,
    /// gzip-compressed tar.
    TarGz,
    /// ZIP.
    Zip,
}

impl Format {
    /// Detect format from file extension, falling back to magic bytes.
    pub fn detect(path: &Path) -> Result<Format, ArchiveError> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "zip" || name.ends_with(".zip") {
            return Ok(Format::Zip);
        }
        if ext == "tgz" || name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            return Ok(Format::TarGz);
        }
        if ext == "tar" || name.ends_with(".tar") {
            return Ok(Format::Tar);
        }
        // Magic-byte sniffing for extension-less files.
        let mut head = [0u8; 4];
        {
            use std::io::Read;
            let mut f = std::fs::File::open(path)?;
            let n = f.read(&mut head)?;
            if n >= 4 {
                if &head[..2] == b"PK" {
                    return Ok(Format::Zip);
                }
                if &head[..2] == b"\x1f\x8b" {
                    return Ok(Format::TarGz);
                }
            }
        }
        Err(ArchiveError::UnsupportedFormat(path.display().to_string()))
    }

    /// Format implied by an output path's extension.
    pub fn for_output(path: &Path) -> Result<Format, ArchiveError> {
        Self::detect(path)
    }
}

/// One archive member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Path inside the archive (sanitised, `/`-separated).
    pub path: String,
    /// Size in bytes (files only; dirs report 0).
    pub size: u64,
    /// Whether this member is a directory.
    pub is_dir: bool,
}

/// Create `archive` containing `inputs` (files and directories, recursive).
pub fn create(archive: &Path, inputs: &[PathBuf], format: Format) -> Result<(), ArchiveError> {
    match format {
        Format::Tar => tar::create(archive, inputs, false),
        Format::TarGz => tar::create(archive, inputs, true),
        Format::Zip => zip::create(archive, inputs),
    }
}

/// List members of `archive`.
pub fn list(archive: &Path) -> Result<Vec<Member>, ArchiveError> {
    match Format::detect(archive)? {
        Format::Tar => tar::list(archive, false),
        Format::TarGz => tar::list(archive, true),
        Format::Zip => zip::list(archive),
    }
}

/// Extract `archive` into `dest`, refusing paths that escape `dest`.
pub fn extract(archive: &Path, dest: &Path) -> Result<Vec<Member>, ArchiveError> {
    std::fs::create_dir_all(dest)?;
    let members = match Format::detect(archive)? {
        Format::Tar => tar::extract(archive, dest, false)?,
        Format::TarGz => tar::extract(archive, dest, true)?,
        Format::Zip => zip::extract(archive, dest)?,
    };
    Ok(members)
}

/// Sanitize an archive-internal path: reject absolute paths and `..`
/// components, normalise separators. Returns `None` for unsafe paths.
pub fn sanitize_member_path(raw: &str) -> Option<PathBuf> {
    let raw = raw.replace('\\', "/");
    let mut out = PathBuf::new();
    for comp in Path::new(&raw).components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if out.as_os_str().is_empty() {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_rejects_traversal() {
        // Arrange + Act + Assert
        assert!(sanitize_member_path("../evil").is_none());
        assert!(sanitize_member_path("a/../../evil").is_none());
        assert!(sanitize_member_path("/abs/path").is_none());
        assert!(sanitize_member_path("ok/dir/file.txt").is_some());
        assert!(sanitize_member_path("./dot/file").is_some());
    }

    #[test]
    fn format_detect_by_extension() {
        // Arrange + Act + Assert
        assert_eq!(Format::detect(Path::new("a.tar")).unwrap(), Format::Tar);
        assert_eq!(Format::detect(Path::new("a.tgz")).unwrap(), Format::TarGz);
        assert_eq!(
            Format::detect(Path::new("a.tar.gz")).unwrap(),
            Format::TarGz
        );
        assert_eq!(Format::detect(Path::new("a.zip")).unwrap(), Format::Zip);
    }

    #[test]
    fn format_detect_by_magic() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("arc-fmt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let z = dir.join("noext-zip");
        std::fs::write(&z, b"PK\x03\x04rest").unwrap();
        let t = dir.join("noext-tgz");
        std::fs::write(&t, b"\x1f\x8b\x08rest").unwrap();
        // Act + Assert
        assert_eq!(Format::detect(&z).unwrap(), Format::Zip);
        assert_eq!(Format::detect(&t).unwrap(), Format::TarGz);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsupported_format_errors() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("arc-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("mystery.bin");
        std::fs::write(&f, b"not an archive").unwrap();
        // Act
        let res = Format::detect(&f);
        // Assert
        assert!(matches!(res, Err(ArchiveError::UnsupportedFormat(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
