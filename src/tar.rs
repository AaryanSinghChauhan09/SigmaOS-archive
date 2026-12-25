//! tar / tar.gz backend.

use crate::{ArchiveError, Format, Member};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn open_reader(path: &Path, gz: bool) -> Result<Box<dyn Read>, ArchiveError> {
    let f = File::open(path)?;
    if gz {
        Ok(Box::new(GzDecoder::new(f)))
    } else {
        Ok(Box::new(f))
    }
}

/// Output sink that knows how to finalize gzip streams (trailer must be
/// written or the archive is corrupt).
enum Out {
    Plain(File),
    Gz(Box<GzEncoder<File>>),
}

impl Write for Out {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Out::Plain(f) => f.write(buf),
            Out::Gz(g) => g.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Out::Plain(f) => f.flush(),
            Out::Gz(g) => g.flush(),
        }
    }
}

impl Out {
    fn finish(self) -> std::io::Result<()> {
        match self {
            Out::Plain(mut f) => f.flush(),
            Out::Gz(g) => g.finish().map(|_| ()),
        }
    }
}

fn open_writer(path: &Path, gz: bool) -> Result<Out, ArchiveError> {
    let f = File::create(path)?;
    Ok(if gz {
        Out::Gz(Box::new(GzEncoder::new(f, Compression::default())))
    } else {
        Out::Plain(f)
    })
}

/// Recursively collect files under `input` as (fs_path, archive_name) pairs.
fn collect_inputs(inputs: &[PathBuf]) -> Result<Vec<(PathBuf, String)>, ArchiveError> {
    let mut out = Vec::new();
    for input in inputs {
        if input.is_dir() {
            for entry in walkdir(input)? {
                let rel = entry
                    .strip_prefix(input.parent().unwrap_or(input))
                    .unwrap_or(&entry)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((entry, rel));
            }
        } else {
            let name = input
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| input.display().to_string());
            out.push((input.clone(), name));
        }
    }
    Ok(out)
}

fn walkdir(root: &Path) -> Result<Vec<PathBuf>, ArchiveError> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let p = entry?.path();
            if p.is_dir() {
                stack.push(p.clone());
                out.push(p);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }
    Ok(out)
}

/// Create a tar (optionally gzipped) archive.
pub fn create(archive: &Path, inputs: &[PathBuf], gz: bool) -> Result<(), ArchiveError> {
    let collected = collect_inputs(inputs)?;
    let w = open_writer(archive, gz)?;
    let mut builder = tar::Builder::new(w);
    for (fs_path, arc_name) in &collected {
        let arc_path = Path::new(arc_name);
        if fs_path.is_dir() {
            builder.append_dir(arc_path, fs_path)?;
        } else {
            let mut f = File::open(fs_path)?;
            builder.append_file(arc_path, &mut f)?;
        }
    }
    let w = builder
        .into_inner()
        .map_err(|e| ArchiveError::Codec(e.to_string()))?;
    w.finish()?;
    Ok(())
}

/// List tar members.
pub fn list(archive: &Path, gz: bool) -> Result<Vec<Member>, ArchiveError> {
    let r = open_reader(archive, gz)?;
    let mut ar = tar::Archive::new(r);
    let mut out = Vec::new();
    for entry in ar
        .entries()
        .map_err(|e| ArchiveError::Corrupt(e.to_string()))?
    {
        let entry = entry.map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
        let path = entry
            .path()
            .map_err(|e| ArchiveError::Corrupt(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        let header = entry.header();
        out.push(Member {
            path,
            size: if header.entry_type().is_file() {
                header.size().unwrap_or(0)
            } else {
                0
            },
            is_dir: header.entry_type().is_dir(),
        });
    }
    Ok(out)
}

/// Extract tar entries manually with path sanitisation.
pub fn extract(archive: &Path, dest: &Path, gz: bool) -> Result<Vec<Member>, ArchiveError> {
    let r = open_reader(archive, gz)?;
    let mut ar = tar::Archive::new(r);
    let mut members = Vec::new();
    for entry in ar
        .entries()
        .map_err(|e| ArchiveError::Corrupt(e.to_string()))?
    {
        let mut entry = entry.map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
        let raw = entry
            .path()
            .map_err(|e| ArchiveError::Corrupt(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        let rel = crate::sanitize_member_path(&raw)
            .ok_or_else(|| ArchiveError::UnsafePath(raw.clone()))?;
        let target = dest.join(&rel);
        let header = entry.header();
        let is_dir = header.entry_type().is_dir();
        if is_dir {
            std::fs::create_dir_all(&target)?;
            members.push(Member {
                path: raw,
                size: 0,
                is_dir: true,
            });
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mode = header.mode().ok();
        let size = header.size().unwrap_or(0);
        let mut f = File::create(&target)?;
        std::io::copy(&mut entry, &mut f)?;
        // Preserve mode when present.
        if let Some(mode) = mode {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode));
        }
        members.push(Member {
            path: raw,
            size,
            is_dir: false,
        });
    }
    Ok(members)
}

/// Format marker used by the dispatcher (kept for symmetry with zip.rs).
#[allow(dead_code)]
pub(crate) fn _format_marker() -> Format {
    Format::Tar
}
