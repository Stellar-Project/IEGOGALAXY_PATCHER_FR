mod archive;
mod backup;
mod download;

#[cfg(test)]
mod tests;

pub use backup::{available_backups, restore_latest_backup};

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use thiserror::Error;

use self::{
    archive::extract_install_content, backup::create_backup_path, download::download_archive,
};

const DOWNLOAD_ATTEMPTS: usize = 3;
const FREE_SPACE_RESERVE_BYTES: u64 = 64 * 1024 * 1024;
const VERSION_FILE_NAME: &str = "iego_patch_version.txt";

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("URL invalide : HTTPS et hôte requis, sans identifiants.")]
    InvalidUrl,
    #[error("Le SHA-256 doit contenir exactement 64 caractères hexadécimaux.")]
    InvalidChecksum,
    #[error("Installation annulée.")]
    Cancelled,
    #[error("Échec du téléchargement : {0}")]
    Download(#[from] reqwest::Error),
    #[error("Réponse HTTP invalide ({status}).")]
    HttpStatus { status: u16 },
    #[error("L’archive dépasse la taille maximale autorisée de 4 Gio.")]
    DownloadTooLarge,
    #[error("Le téléchargement est incomplet : reçu {received} octets sur {expected}.")]
    IncompleteDownload { received: u64, expected: u64 },
    #[error("Erreur de fichier : {0}")]
    Io(#[from] std::io::Error),
    #[error("Archive ZIP invalide : {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(
        "Espace disque insuffisant : {available} octets disponibles, {required} octets requis."
    )]
    InsufficientSpace { available: u64, required: u64 },
    #[error("Le SHA-256 de l'archive ne correspond pas. Attendu : {expected}, obtenu : {actual}.")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("Archive refusée : {0}")]
    UnsafeArchive(String),
    #[error("L’archive ne contient pas les fichiers du jeu demandé.")]
    MissingGameContent,
    #[error("Aucun fichier n'a été extrait de l'archive.")]
    EmptyArchive,
    #[error("La destination doit être un dossier qui n'est pas la racine d'un volume.")]
    InvalidDestination,
    #[error("Cette destination est protégée : choisissez un dossier de mods ou une carte SD.")]
    ProtectedDestination,
    #[error(
        "Impossible de finaliser l'installation : {install_error}. La restauration a également échoué : {restore_error}"
    )]
    RollbackFailed {
        install_error: String,
        restore_error: String,
    },
    #[error("Aucune sauvegarde disponible pour cette destination.")]
    NoBackup,
}

#[derive(Clone, Debug)]
pub struct InstallSpec {
    pub url: String,
    pub expected_sha256: String,
    pub patch_version: String,
    pub destination: PathBuf,
    pub layout: InstallLayout,
    pub timeout_seconds: u64,
    pub backup_retention_count: usize,
}

#[derive(Clone, Debug)]
pub enum InstallLayout {
    ModsDir { title_id: String },
    SdCard { title_id: String },
}

impl InstallLayout {
    pub fn title_id(&self) -> &str {
        match self {
            Self::ModsDir { title_id } | Self::SdCard { title_id } => title_id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallPhase {
    Downloading,
    Verifying,
    CheckingSpace,
    Extracting,
    BackingUp,
    Installing,
    Restoring,
    Completed,
}

#[derive(Clone, Debug)]
pub struct InstallProgress {
    pub phase: InstallPhase,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub message: String,
}

pub fn content_path(layout: &InstallLayout, selected: &Path) -> Result<PathBuf, InstallError> {
    validate_selected_path(selected)?;
    Ok(match layout {
        InstallLayout::ModsDir { .. } => selected.join("Romfs"),
        InstallLayout::SdCard { title_id } => selected
            .join("luma")
            .join("titles")
            .join(title_id)
            .join("Romfs"),
    })
}

pub fn metadata_path(layout: &InstallLayout, selected: &Path) -> Result<PathBuf, InstallError> {
    Ok(content_path(layout, selected)?.join(VERSION_FILE_NAME))
}

pub fn installed_version(layout: &InstallLayout, selected: &Path) -> Option<String> {
    let path = metadata_path(layout, selected).ok()?;
    let version = fs::read_to_string(path).ok()?;
    let version = version.trim();
    (!version.is_empty()).then(|| version.to_owned())
}

pub fn install<F>(
    spec: &InstallSpec,
    cancelled: &AtomicBool,
    mut report: F,
) -> Result<(), InstallError>
where
    F: FnMut(InstallProgress),
{
    validate_spec(spec)?;
    let destination = content_path(&spec.layout, &spec.destination)?;
    let parent = destination
        .parent()
        .ok_or(InstallError::InvalidDestination)?;
    fs::create_dir_all(parent)?;

    let download_dir = tempfile::tempdir()?;
    let archive_path = download_dir.path().join("patch.zip");
    let mut last_download_error = None;

    for attempt in 1..=DOWNLOAD_ATTEMPTS {
        check_cancelled(cancelled)?;
        report(InstallProgress {
            phase: InstallPhase::Downloading,
            downloaded_bytes: 0,
            total_bytes: None,
            message: format!("Téléchargement (tentative {attempt}/{DOWNLOAD_ATTEMPTS})…"),
        });

        match download_archive(
            &spec.url,
            &archive_path,
            spec.timeout_seconds,
            cancelled,
            &mut report,
        ) {
            Ok(()) => {
                last_download_error = None;
                break;
            }
            Err(InstallError::Cancelled) => return Err(InstallError::Cancelled),
            Err(error) => last_download_error = Some(error),
        }
    }

    if let Some(error) = last_download_error {
        return Err(error);
    }

    check_cancelled(cancelled)?;
    report(InstallProgress {
        phase: InstallPhase::Verifying,
        downloaded_bytes: 0,
        total_bytes: None,
        message: "Vérification SHA-256…".to_owned(),
    });
    download::verify_sha256(&archive_path, &spec.expected_sha256)?;

    check_cancelled(cancelled)?;
    report(InstallProgress {
        phase: InstallPhase::CheckingSpace,
        downloaded_bytes: 0,
        total_bytes: None,
        message: "Vérification de l’espace disque…".to_owned(),
    });
    let expanded_size = archive::expanded_size(&archive_path)?;
    let required_space = expanded_size.saturating_add(FREE_SPACE_RESERVE_BYTES);
    let available_space = fs2::available_space(parent)?;
    if available_space < required_space {
        return Err(InstallError::InsufficientSpace {
            available: available_space,
            required: required_space,
        });
    }

    check_cancelled(cancelled)?;
    report(InstallProgress {
        phase: InstallPhase::Extracting,
        downloaded_bytes: 0,
        total_bytes: None,
        message: "Extraction sécurisée des fichiers…".to_owned(),
    });

    let stage = tempfile::Builder::new()
        .prefix(".iego-staging-")
        .tempdir_in(parent)?;
    let staged_content = stage.path().join("content");
    let extracted_files = extract_install_content(
        &archive_path,
        &staged_content,
        cancelled,
        spec.layout.title_id(),
    )?;
    if extracted_files == 0 {
        return Err(InstallError::EmptyArchive);
    }
    fs::write(
        staged_content.join(VERSION_FILE_NAME),
        spec.patch_version.as_bytes(),
    )?;

    check_cancelled(cancelled)?;
    let backup = if destination.exists() {
        report(InstallProgress {
            phase: InstallPhase::BackingUp,
            downloaded_bytes: 0,
            total_bytes: None,
            message: "Sauvegarde de l'installation actuelle…".to_owned(),
        });
        Some(create_backup_path(&destination)?)
    } else {
        None
    };
    if let Some(backup_path) = &backup {
        fs::rename(&destination, backup_path)?;
    }

    report(InstallProgress {
        phase: InstallPhase::Installing,
        downloaded_bytes: 0,
        total_bytes: None,
        message: "Installation des fichiers…".to_owned(),
    });

    let staged_path = staged_content;
    let stage_root = stage.keep();
    if let Err(install_error) = fs::rename(&staged_path, &destination) {
        let _ = fs::remove_dir_all(&stage_root);
        if let Some(backup_path) = &backup
            && let Err(restore_error) = fs::rename(backup_path, &destination)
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
        message: "Installation terminée.".to_owned(),
    });
    if backup.is_some() {
        backup::prune_backups(&destination, spec.backup_retention_count);
    }
    Ok(())
}

fn validate_spec(spec: &InstallSpec) -> Result<(), InstallError> {
    let url = reqwest::Url::parse(&spec.url).map_err(|_| InstallError::InvalidUrl)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(InstallError::InvalidUrl);
    }
    let checksum = spec.expected_sha256.trim();
    if checksum.len() != 64 || !checksum.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(InstallError::InvalidChecksum);
    }
    Ok(())
}

fn validate_selected_path(path: &Path) -> Result<(), InstallError> {
    if path.as_os_str().is_empty() || path.file_name().is_none() {
        return Err(InstallError::InvalidDestination);
    }
    if path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(InstallError::InvalidDestination);
    }
    if let Ok(metadata) = fs::symlink_metadata(path)
        && metadata.file_type().is_symlink()
    {
        return Err(InstallError::InvalidDestination);
    }
    if is_protected_path(path) {
        return Err(InstallError::ProtectedDestination);
    }
    Ok(())
}

fn is_protected_path(path: &Path) -> bool {
    let path = match fs::canonicalize(path) {
        Ok(path) => path,
        Err(_) => {
            let Some(parent) = path
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok())
            else {
                return false;
            };
            let Some(name) = path.file_name() else {
                return false;
            };
            parent.join(name)
        }
    };

    let protected = [
        std::env::var_os("USERPROFILE").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
        directories::UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf()),
        directories::UserDirs::new()
            .and_then(|dirs| dirs.document_dir().map(|path| path.to_path_buf())),
        directories::UserDirs::new()
            .and_then(|dirs| dirs.desktop_dir().map(|path| path.to_path_buf())),
        directories::BaseDirs::new().map(|dirs| dirs.config_dir().to_path_buf()),
        directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf()),
    ];

    protected.into_iter().flatten().any(|protected| {
        let Ok(protected) = fs::canonicalize(protected) else {
            return false;
        };
        path == protected
    })
}

pub(super) fn check_cancelled(cancelled: &AtomicBool) -> Result<(), InstallError> {
    if cancelled.load(Ordering::Relaxed) {
        Err(InstallError::Cancelled)
    } else {
        Ok(())
    }
}
