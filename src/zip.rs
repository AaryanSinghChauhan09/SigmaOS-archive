//! ZIP backend (deflate via the `zip` crate).

use crate::{ArchiveError, Member};
use std::fs::File;

use std::path::{Path, PathBuf};

fn collect_inputs(inputs: &[PathBuf]) -> Result<Vec<(PathBuf, String)>, ArchiveError> {
    let mut out = Vec::new();
    for input in inputs {
        if input.is_dir() {
            let mut stack = vec![input.clone()];
            while let Some(dir) = stack.pop() {
                for entry in std::fs::read_dir(&dir)? {
                    let p = entry?.path();
                    if p.is_dir() {
                        stack.push(p.clone());
                    }
                    let rel = p
                        .strip_prefix(input.parent().unwrap_or(input))
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((p.clone(), rel));
                    if p.is_dir() {
                        // ensure explicit dir entry later via is_dir check at write time
                    }
                }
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

/// Create a ZIP archive (deflate).
pub fn create(archive: &Path, inputs: &[PathBuf]) -> Result<(), ArchiveError> {
    let file = File::create(archive)?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (fs_path, arc_name) in collect_inputs(inputs)? {
        if fs_path.is_dir() {
            zw.add_directory(format!("{arc_name}/"), opts)
                .map_err(|e| ArchiveError::Codec(e.to_string()))?;
        } else {
            zw.start_file(arc_name, opts)
                .map_err(|e| ArchiveError::Codec(e.to_string()))?;
            let mut f = File::open(&fs_path)?;
            std::io::copy(&mut f, &mut zw)?;
        }
    }
    zw.finish()
        .map_err(|e| ArchiveError::Codec(e.to_string()))?;
    Ok(())
}

/// List ZIP members.
pub fn list(archive: &Path) -> Result<Vec<Member>, ArchiveError> {
    let f = File::open(archive)?;
    let mut za = zip::ZipArchive::new(f).map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
    let mut out = Vec::with_capacity(za.len());
    for i in 0..za.len() {
        let file = za
            .by_index(i)
            .map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
        let name = file.name().replace('\\', "/");
        out.push(Member {
            is_dir: file.is_dir(),
            size: file.size(),
            path: name,
        });
    }
    Ok(out)
}

/// Extract ZIP entries; `enclosed_name` rejects traversal entries.
pub fn extract(archive: &Path, dest: &Path) -> Result<Vec<Member>, ArchiveError> {
    let f = File::open(archive)?;
    let mut za = zip::ZipArchive::new(f).map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
    let mut members = Vec::with_capacity(za.len());
    for i in 0..za.len() {
        let mut file = za
            .by_index(i)
            .map_err(|e| ArchiveError::Corrupt(e.to_string()))?;
        let raw = file.name().replace('\\', "/");
        // enclosed_name() returns None for absolute/traversal paths.
        let enclosed = file
            .enclosed_name()
            .ok_or_else(|| ArchiveError::UnsafePath(raw.clone()))?;
        // Defence in depth: re-check the normalised path ourselves.
        let rel = crate::sanitize_member_path(&enclosed.to_string_lossy())
            .ok_or_else(|| ArchiveError::UnsafePath(raw.clone()))?;
        let target = dest.join(&rel);
        if file.is_dir() {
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
        let mut out = File::create(&target)?;
        std::io::copy(&mut file, &mut out)?;
        if let Some(mode) = file.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode));
        }
        members.push(Member {
            path: raw,
            size: file.size(),
            is_dir: false,
        });
    }
    Ok(members)
}
