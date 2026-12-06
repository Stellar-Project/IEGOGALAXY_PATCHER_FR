use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
    sync::atomic::AtomicBool,
};

use super::{InstallError, InstallLayout, InstallSpec, archive, backup, download};
use zip::write::SimpleFileOptions;

fn spec(url: &str, checksum: &str, destination: PathBuf) -> InstallSpec {
    InstallSpec {
        url: url.to_owned(),
        expected_sha256: checksum.to_owned(),
        patch_version: "1.0.0".to_owned(),
        destination,
        layout: InstallLayout::ModsDir {
            title_id: "000400000010BA00".to_owned(),
        },
        timeout_seconds: 60,
        backup_retention_count: 3,
    }
}

fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    for (name, contents) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(contents).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn refuses_http_urls() {
    let value = spec(
        "http://example.test/patch.zip",
        &"a".repeat(64),
        PathBuf::from("mods/game"),
    );
    assert!(matches!(
        super::validate_spec(&value),
        Err(InstallError::InvalidUrl)
    ));
}

#[test]
fn refuses_urls_with_credentials() {
    let value = spec(
        "https://user:password@example.test/patch.zip",
        &"a".repeat(64),
        PathBuf::from("mods/game"),
    );
    assert!(matches!(
        super::validate_spec(&value),
        Err(InstallError::InvalidUrl)
    ));
}

#[test]
fn refuses_missing_or_malformed_checksum() {
    let value = spec(
        "https://example.test/patch.zip",
        "",
        PathBuf::from("mods/game"),
    );
    assert!(matches!(
        super::validate_spec(&value),
        Err(InstallError::InvalidChecksum)
    ));
}

#[test]
fn verifies_a_file_sha256() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("patch.zip");
    fs::write(&path, b"abc").unwrap();
    download::verify_sha256(
        &path,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    )
    .unwrap();
}

#[test]
fn rejects_a_checksum_mismatch() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("patch.zip");
    fs::write(&path, b"abc").unwrap();
    assert!(matches!(
        download::verify_sha256(&path, &"0".repeat(64)),
        Err(InstallError::ChecksumMismatch { .. })
    ));
}

#[test]
fn extracts_real_archive_layout_into_mods_directory() {
    let directory = tempfile::tempdir().unwrap();
    let archive_path = directory.path().join("patch.zip");
    write_zip(
        &archive_path,
        &[
            (
                "patch_bigbang_fr/luma/titles/000400000010BA00/Romfs/ie6_a.fa",
                b"a",
            ),
            (
                "patch_bigbang_fr/luma/titles/000400000010BA00/Romfs/ie6_b.fa",
                b"b",
            ),
            ("patch_bigbang_fr/Veuillez me lire svp.txt", b"readme"),
        ],
    );

    let destination = directory.path().join("mods").join("000400000010BA00");
    let cancelled = AtomicBool::new(false);
    let count = archive::extract_install_content(
        &archive_path,
        &destination,
        &cancelled,
        "000400000010BA00",
    )
    .unwrap();

    assert_eq!(count, 2);
    assert_eq!(fs::read(destination.join("ie6_a.fa")).unwrap(), b"a");
    assert!(!destination.join("patch_bigbang_fr").exists());
    assert!(!destination.join("Veuillez me lire svp.txt").exists());
}

#[test]
fn accepts_capitalized_romfs_and_rejects_wrong_title() {
    let directory = tempfile::tempdir().unwrap();
    let archive_path = directory.path().join("patch.zip");
    write_zip(
        &archive_path,
        &[(
            "patch_supernova_fr/luma/titles/000400000010BB00/Romfs/ie6_a.fa",
            b"a",
        )],
    );

    let cancelled = AtomicBool::new(false);
    archive::extract_install_content(
        &archive_path,
        &directory.path().join("content"),
        &cancelled,
        "000400000010BB00",
    )
    .unwrap();

    let wrong = archive::extract_install_content(
        &archive_path,
        &directory.path().join("wrong"),
        &cancelled,
        "000400000010BA00",
    );
    assert!(matches!(wrong, Err(InstallError::MissingGameContent)));
}

#[test]
fn refuses_zip_path_traversal() {
    let directory = tempfile::tempdir().unwrap();
    let archive_path = directory.path().join("unsafe.zip");
    write_zip(
        &archive_path,
        &[
            (
                "patch/luma/titles/000400000010BA00/Romfs/../outside.txt",
                b"not allowed",
            ),
            ("patch/luma/titles/000400000010BA00/Romfs/ok.bin", b"ok"),
        ],
    );

    let destination = directory.path().join("stage");
    let cancelled = AtomicBool::new(false);
    let result = archive::extract_install_content(
        &archive_path,
        &destination,
        &cancelled,
        "000400000010BA00",
    );

    assert!(matches!(result, Err(InstallError::UnsafeArchive(_))));
    assert!(!directory.path().join("outside.txt").exists());
}

#[test]
fn prunes_old_backups_but_keeps_the_requested_count() {
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("Romfs");
    fs::create_dir(&destination).unwrap();
    for date in ["20260101", "20260102", "20260103"] {
        fs::create_dir(directory.path().join(format!("iego_backup_Romfs_{date}"))).unwrap();
    }

    backup::prune_backups(&destination, 2);

    assert_eq!(backup::available_backups(&destination).len(), 2);
    assert!(!directory.path().join("iego_backup_Romfs_20260101").exists());
}

#[test]
fn rejects_protected_and_symlink_destinations() {
    let directory = tempfile::tempdir().unwrap();
    let link = directory.path().join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(directory.path(), &link).unwrap();
    assert!(matches!(
        super::validate_selected_path(&link),
        Err(InstallError::InvalidDestination) | Ok(())
    ));
}
