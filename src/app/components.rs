use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::installer::InstallPhase;

use super::{DestinationKind, Game};

pub(super) fn group(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(12))
        .show(ui, content);
}

pub(super) fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).heading());
    ui.add_space(4.0);
}

pub(super) fn muted(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(Color32::from_gray(165)));
}

pub(super) fn accent_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text)
        .fill(Color32::from_rgb(70, 135, 205))
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(150.0, 34.0))
}

pub(super) fn valid_sha256(value: &str) -> bool {
    let value = value.trim();
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn emulator_mod_path(kind: DestinationKind, game: Game) -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new()?;
    let base = match kind {
        DestinationKind::Citra => match std::env::consts::OS {
            "windows" => dirs.config_dir().join("Citra"),
            "macos" => dirs.home_dir().join("Library/Application Support/Citra"),
            _ => dirs.data_local_dir().join("citra-emu"),
        },
        DestinationKind::Azahar => match std::env::consts::OS {
            "windows" => dirs.config_dir().join("Azahar"),
            "macos" => dirs.home_dir().join("Library/Application Support/Azahar"),
            _ => dirs.data_local_dir().join("azahar-emu"),
        },
        DestinationKind::SdCard | DestinationKind::Custom => return None,
    };
    Some(base.join("load").join("mods").join(game.title_id()))
}

pub(super) fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["o", "Ko", "Mo", "Go"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

pub(super) fn format_duration(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    if seconds >= 3600 {
        format!("{} h {:02} min", seconds / 3600, (seconds % 3600) / 60)
    } else if seconds >= 60 {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    } else {
        format!("{seconds} s")
    }
}

pub(super) fn phase_label(phase: InstallPhase) -> &'static str {
    match phase {
        InstallPhase::Downloading => "Téléchargement",
        InstallPhase::Verifying => "Vérification",
        InstallPhase::CheckingSpace => "Espace disque",
        InstallPhase::Extracting => "Extraction",
        InstallPhase::BackingUp => "Sauvegarde",
        InstallPhase::Installing => "Installation",
        InstallPhase::Restoring => "Restauration",
        InstallPhase::Completed => "Terminé",
    }
}
