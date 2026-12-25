//! Integration tests — create/list/extract round-trips for all formats.

use sigmaos_archive_lib::{create, extract, list, ArchiveError, Format};
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(tag: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("arc-it-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&base);
    let src = base.join("src");
    fs::create_dir_all(src.join("sub/deep")).unwrap();
    fs::write(src.join("hello.txt"), "hello world").unwrap();
    fs::write(src.join("sub/deep/data.bin"), vec![0u8; 4096]).unwrap();
    fs::write(src.join("sub/note.md"), "# note\n").unwrap();
    (base, src)
}

fn cleanup(p: &Path) {
    let _ = fs::remove_dir_all(p);
}

#[test]
fn tar_roundtrip() {
    // Arrange
    let (base, src) = fixture("tar");
    let arc = base.join("out.tar");
    // Act
    create(&arc, std::slice::from_ref(&src), Format::Tar).unwrap();
    let members = list(&arc).unwrap();
    let dest = base.join("out-tar");
    let extracted = extract(&arc, &dest).unwrap();
    // Assert
    assert!(members
        .iter()
        .any(|m| m.path.ends_with("hello.txt") && m.size == 11));
    assert!(members
        .iter()
        .any(|m| m.path.contains("data.bin") && m.size == 4096));
    assert_eq!(extracted.len(), members.len());
    assert_eq!(
        fs::read(dest.join("src/hello.txt")).unwrap(),
        b"hello world"
    );
    assert_eq!(
        fs::metadata(dest.join("src/sub/deep/data.bin"))
            .unwrap()
            .len(),
        4096
    );
    cleanup(&base);
}

#[test]
fn tar_gz_roundtrip() {
    // Arrange
    let (base, src) = fixture("tgz");
    let arc = base.join("out.tgz");
    // Act
    create(&arc, std::slice::from_ref(&src), Format::TarGz).unwrap();
    let dest = base.join("out-tgz");
    extract(&arc, &dest).unwrap();
    // Assert
    assert_eq!(fs::read(dest.join("src/sub/note.md")).unwrap(), b"# note\n");
    cleanup(&base);
}

#[test]
fn zip_roundtrip() {
    // Arrange
    let (base, src) = fixture("zip");
    let arc = base.join("out.zip");
    // Act
    create(&arc, std::slice::from_ref(&src), Format::Zip).unwrap();
    let members = list(&arc).unwrap();
    let dest = base.join("out-zip");
    extract(&arc, &dest).unwrap();
    // Assert
    assert!(members.iter().any(|m| m.path.ends_with("hello.txt")));
    assert!(members.iter().any(|m| m.is_dir));
    assert_eq!(
        fs::read(dest.join("src/hello.txt")).unwrap(),
        b"hello world"
    );
    cleanup(&base);
}

#[test]
fn single_file_archive() {
    // Arrange
    let (base, src) = fixture("single");
    let arc = base.join("one.tar");
    let file = src.join("hello.txt");
    // Act
    create(&arc, &[file], Format::Tar).unwrap();
    let dest = base.join("one-out");
    extract(&arc, &dest).unwrap();
    // Assert — stored under bare file name
    assert!(dest.join("hello.txt").exists());
    cleanup(&base);
}

#[test]
fn zip_slip_entry_is_rejected() {
    // Arrange — craft a zip containing an unsafe member name.
    let (base, _src) = fixture("slip");
    let arc = base.join("evil.zip");
    {
        let f = fs::File::create(&arc).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("../escape.txt", opts).unwrap();
        use std::io::Write;
        zw.write_all(b"pwned").unwrap();
        zw.finish().unwrap();
    }
    // Act
    let res = extract(&arc, &base.join("dest"));
    // Assert
    assert!(matches!(res, Err(ArchiveError::UnsafePath(_))));
    assert!(!base.join("escape.txt").exists());
    cleanup(&base);
}

#[test]
fn corrupt_archive_errors() {
    // Arrange
    let (base, _src) = fixture("corrupt");
    let arc = base.join("bad.tar");
    fs::write(&arc, b"this is not a tar file at all............").unwrap();
    // Act
    let res = list(&arc);
    // Assert — tar reader errors out (entries() fails on garbage)
    assert!(res.is_err());
    cleanup(&base);
}
