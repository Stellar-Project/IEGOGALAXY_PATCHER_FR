use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use super::{InstallError, InstallPhase, InstallProgress, check_cancelled, validate_selected_path};

const BACKUP_PREFIX: &str = "iego_backup_";

pub fn available_backups(destination: &Path) -> Vec<PathBuf> {
    let Some(parent) = destination.parent() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };

    let destination_name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let prefix = format!("{BACKUP_PREFIX}{destination_name}_").to_lowercase();
    let mut backups: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            fs::symlink_metadata(path)
                .map(|metadata| metadata.is_dir())
                .unwrap_or(false)
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.to_lowercase().starts_with(&prefix))
        })
        .collect();
    backups.sort();
    backups.reverse();
    backups
}

pub fn restore_latest_backup<F>(
    destination: &Path,
    cancelled: &AtomicBool,
    mut report: F,
) -> Result<(), InstallError>
where
    F: FnMut(InstallProgress),
{
    validate_selected_path(destination)?;
    let backup = available_backups(destination)
        .into_iter()
        .next()
        .ok_or(InstallError::NoBackup)?;
    let parent = destination
        .parent()
        .ok_or(InstallError::InvalidDestination)?;
    let stage = tempfile::Builder::new()
        .prefix(".iego-restore-")
        .tempdir_in(parent)?;

    report(InstallProgress {
        phase: InstallPhase::Restoring,
        downloaded_bytes: 0,
        total_bytes: None,
        message: format!(
            "Préparation de la restauration depuis {}…",
            backup.display()
        ),
    });
    copy_directory(&backup, &stage.path().join("content"), cancelled)?;

    let safety_backup = if destination.exists() {
        Some(create_backup_path(destination)?)
    } else {
        None
    };
    if let Some(path) = &safety_backup {
        fs::rename(destination, path)?;
    }

    let staged_path = stage.path().join("content");
    let stage_root = stage.keep();
    if let Err(install_error) = fs::rename(&staged_path, destination) {
        let _ = fs::remove_dir_all(&stage_root);
        if let Some(path) = &safety_backup
            && let Err(restore_error) = fs::rename(path, destination)
        {
            return Err(InstallError::RollbackFailed {
                install_error: install_error.to_string(),
                restore_error: restore_error.to_string(),
            });
        }
        return Err(InstallError::Io(install_error));
    }
    let _ = fs::remove_dir_all(stage_root);

    report(InstallProgress {
        phase: InstallPhase::Completed,
        downloaded_bytes: 0,
        total_bytes: None,
        message: "Sauvegarde restaurée.".to_owned(),
    });
    Ok(())
}

pub(super) fn create_backup_path(destination: &Path) -> Result<PathBuf, InstallError> {
    let parent = destination
        .parent()
        .ok_or(InstallError::InvalidDestination)?;
    let name = destination
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or(InstallError::InvalidDestination)?;
    let timestamp = jiff::Zoned::now().strftime("%Y%m%d_%H%M%S");
    let mut candidate = parent.join(format!("{BACKUP_PREFIX}{name}_{timestamp}"));
    let mut suffix = 1;
    while candidate.exists() {
        candidate = parent.join(format!("{BACKUP_PREFIX}{name}_{timestamp}_{suffix}"));
        suffix += 1;
    }
    Ok(candidate)
}

pub(super) fn prune_backups(destination: &Path, keep: usize) {
    if keep == usize::MAX {
        return;
    }
    for path in available_backups(destination).into_iter().skip(keep) {
        if fs::symlink_metadata(&path)
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false)
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn copy_directory(
    source: &Path,
    destination: &Path,
    cancelled: &AtomicBool,
) -> Result<(), InstallError> {
    for entry in fs::read_dir(source)? {
        check_cancelled(cancelled)?;
        let entry = entry?;
        let source_path = entry.path();
        let metadata = fs::symlink_metadata(&source_path)?;
        let destination_path = destination.join(entry.file_name());
        if metadata.file_type().is_symlink() {
            return Err(InstallError::UnsafeArchive(
                "la sauvegarde contient un lien symbolique".into(),
            ));
        }
        if metadata.is_dir() {
            fs::create_dir(&destination_path)?;
            copy_directory(&source_path, &destination_path, cancelled)?;
        } else if metadata.is_file() {
            fs::copy(&source_path, &destination_path)?;
        }
    }
    Ok(())
}
