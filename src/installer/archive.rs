use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
};

use zip::ZipArchive;

use super::{InstallError, check_cancelled};

const MAX_EXTRACTED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 100_000;

pub(super) fn extract_install_content(
    archive_path: &Path,
    destination: &Path,
    cancelled: &AtomicBool,
    title_id: &str,
) -> Result<usize, InstallError> {
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(InstallError::UnsafeArchive(format!(
            "trop d'entrées ({})",
            archive.len()
        )));
    }

    let wrapper = common_wrapper_directory(&mut archive)?;
    let mut extracted_files = 0;
    let mut extracted_bytes = 0_u64;
    let mut seen_paths = HashSet::new();

    for index in 0..archive.len() {
        check_cancelled(cancelled)?;
        let mut entry = archive.by_index(index)?;
        let raw_name = entry.name()?.replace('\\', "/");
        let relative_name = strip_wrapper(&raw_name, wrapper.as_deref());
        if relative_name.is_empty() {
            continue;
        }

        let segments: Vec<_> = relative_name
            .split('/')
            .filter(|segment| !segment.is_empty() && *segment != ".")
            .collect();
        if segments.first().is_some_and(|first| *first == "..") {
            return Err(InstallError::UnsafeArchive("remontée de dossier".into()));
        }

        let Some(content_relative) = content_relative_path(&segments, title_id)? else {
            continue;
        };
        if content_relative.is_empty() {
            continue;
        }

        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(InstallError::UnsafeArchive(
                "les liens symboliques ne sont pas autorisés".into(),
            ));
        }

        let normalized = content_relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
            .join("/");
        if !seen_paths.insert(normalized) {
            return Err(InstallError::UnsafeArchive(
                "entrée dupliquée dans l'archive".into(),
            ));
        }

        let output_path = destination.join(&content_relative);
        if entry.is_dir() {
            fs::create_dir_all(&output_path)?;
            continue;
        }

        let declared_size = entry.size();
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output_path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    InstallError::UnsafeArchive("entrée dupliquée dans l'archive".into())
                } else {
                    InstallError::Io(error)
                }
            })?;

        let mut written_entry = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            check_cancelled(cancelled)?;
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            written_entry = written_entry.saturating_add(read as u64);
            extracted_bytes = extracted_bytes.saturating_add(read as u64);
            if extracted_bytes > MAX_EXTRACTED_BYTES {
                return Err(InstallError::UnsafeArchive(
                    "taille décompressée supérieure à 8 Gio".into(),
                ));
            }
            output.write_all(&buffer[..read])?;
        }

        if written_entry != declared_size {
            return Err(InstallError::UnsafeArchive(
                "taille réelle d’un fichier différente de la taille annoncée".into(),
            ));
        }
        extracted_files += 1;
    }

    if extracted_files == 0 {
        return Err(InstallError::MissingGameContent);
    }
    Ok(extracted_files)
}

pub(super) fn expanded_size(archive_path: &Path) -> Result<u64, InstallError> {
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(InstallError::UnsafeArchive(format!(
            "trop d’entrées ({})",
            archive.len()
        )));
    }
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        if !entry.is_dir() {
            total = total.saturating_add(entry.size());
            if total > MAX_EXTRACTED_BYTES {
                return Err(InstallError::UnsafeArchive(
                    "taille décompressée supérieure à 8 Gio".into(),
                ));
            }
        }
    }
    Ok(total)
}

fn content_relative_path(
    segments: &[&str],
    title_id: &str,
) -> Result<Option<std::path::PathBuf>, InstallError> {
    if segments.len() < 5 {
        return Ok(None);
    }
    if !segments[0].eq_ignore_ascii_case("luma") || !segments[1].eq_ignore_ascii_case("titles") {
        return Ok(None);
    }
    if !segments[2].eq_ignore_ascii_case(title_id) {
        return Err(InstallError::MissingGameContent);
    }
    if !segments[3].eq_ignore_ascii_case("romfs") {
        return Err(InstallError::UnsafeArchive(
            "chemin inattendu dans luma/titles".into(),
        ));
    }

    let mut path = std::path::PathBuf::new();
    for segment in &segments[4..] {
        if *segment == ".." {
            return Err(InstallError::UnsafeArchive("remontée de dossier".into()));
        }
        path.push(segment);
    }
    Ok(Some(path))
}

fn strip_wrapper<'a>(name: &'a str, wrapper: Option<&str>) -> &'a str {
    let Some(wrapper) = wrapper else {
        return name;
    };
    let prefix = format!("{wrapper}/");
    name.strip_prefix(&prefix).unwrap_or(name)
}

fn common_wrapper_directory(
    archive: &mut ZipArchive<File>,
) -> Result<Option<String>, InstallError> {
    let mut common_root: Option<String> = None;
    let mut has_nested_entry = false;

    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let name = entry.name()?.replace('\\', "/");
        let Some((root, remainder)) = name.split_once('/') else {
            return Ok(None);
        };
        if root.is_empty() || root.eq_ignore_ascii_case("luma") {
            return Ok(None);
        }
        if let Some(existing) = &common_root {
            if existing != root {
                return Ok(None);
            }
        } else {
            common_root = Some(root.to_owned());
        }
        has_nested_entry |= !remainder.is_empty();
    }

    Ok(if has_nested_entry { common_root } else { None })
}
