use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

pub(crate) fn append(line: &str) {
    let Some(directory) = log_directory() else {
        return;
    };
    if fs::create_dir_all(&directory).is_err() {
        return;
    }
    let path = directory.join("patcher.log");
    if fs::metadata(&path)
        .map(|metadata| metadata.len() > 2 * 1024 * 1024)
        .unwrap_or(false)
    {
        let _ = fs::rename(&path, directory.join("patcher.old.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let sanitized = line.replace(['\r', '\n'], " ");
        let _ = writeln!(file, "{}", sanitized);
    }
}

pub(crate) fn directory() -> Option<PathBuf> {
    let project = directories::ProjectDirs::from("fr", "Stellar Project", "IEGO Galaxy Patcher")?;
    Some(project.data_dir().join("logs"))
}

fn log_directory() -> Option<PathBuf> {
    directory()
}
