use std::path::{Path, PathBuf};

#[cfg(not(windows))]
use std::fs;

/// Profondeur maximale d'exploration : une boucle de liens symboliques ne doit
/// pas provoquer de récursion infinie.
#[cfg(not(windows))]
const MAX_SCAN_DEPTH: usize = 3;

pub(super) fn detect_sd_cards() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    #[cfg(windows)]
    for letter in b'D'..=b'Z' {
        let root = PathBuf::from(format!(r"{}:\", letter as char));
        if is_sd_root(&root) {
            roots.push(root);
        }
    }

    #[cfg(target_os = "macos")]
    scan_directory(Path::new("/Volumes"), &mut roots, MAX_SCAN_DEPTH);

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(user) = std::env::var("USER") {
            let media = Path::new("/media").join(user);
            scan_directory(&media, &mut roots, MAX_SCAN_DEPTH);
        }
        scan_directory(Path::new("/run/media"), &mut roots, MAX_SCAN_DEPTH);
        scan_directory(Path::new("/mnt"), &mut roots, MAX_SCAN_DEPTH);
    }

    roots.sort();
    roots.dedup();
    roots
}

#[cfg(not(windows))]
fn scan_directory(parent: &Path, roots: &mut Vec<PathBuf>, depth: usize) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_sd_root(&path) {
            roots.push(path);
        } else if path.is_dir() {
            scan_directory(&path, roots, depth - 1);
        }
    }
}

fn is_sd_root(path: &Path) -> bool {
    path.is_dir()
        && (path.join("luma").is_dir()
            || path.join("Nintendo 3DS").is_dir()
            || path.join("Nintendo3DS").is_dir())
}
