use eframe::egui;

use crate::config::ThemeMode;

use super::{PatcherApp, components};

impl PatcherApp {
    pub(super) fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let previous_settings = (
            self.timeout_seconds,
            self.backup_retention_count,
            self.theme_mode,
        );
        ui.heading("Paramètres");
        components::muted(ui, "Délais réseau, sauvegardes et journaux.");
        ui.add_space(16.0);

        components::section_title(ui, "Téléchargement");
        components::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Délai par tentative");
                egui::ComboBox::from_id_salt("network_timeout")
                    .selected_text(format!("{} secondes", self.timeout_seconds))
                    .show_ui(ui, |ui| {
                        for seconds in [30_u64, 60, 120, 300] {
                            ui.selectable_value(
                                &mut self.timeout_seconds,
                                seconds,
                                format!("{seconds} secondes"),
                            );
                        }
                    });
            });
        });

        ui.add_space(14.0);
        components::section_title(ui, "Sauvegardes");
        components::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Nombre à conserver");
                egui::ComboBox::from_id_salt("backup_retention")
                    .selected_text(match self.backup_retention_count {
                        1 => "1 sauvegarde".to_owned(),
                        3 => "3 sauvegardes".to_owned(),
                        5 => "5 sauvegardes".to_owned(),
                        _ => "Toutes".to_owned(),
                    })
                    .show_ui(ui, |ui| {
                        for (count, label) in [
                            (1_usize, "1 sauvegarde"),
                            (3, "3 sauvegardes"),
                            (5, "5 sauvegardes"),
                            (usize::MAX, "Toutes"),
                        ] {
                            ui.selectable_value(&mut self.backup_retention_count, count, label);
                        }
                    });
            });
            components::muted(
                ui,
                "La sauvegarde la plus récente est gardée après une mise à jour.",
            );
        });
        ui.add_space(14.0);
        components::section_title(ui, "Apparence");
        components::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Thème");
                egui::ComboBox::from_id_salt("theme_mode")
                    .selected_text(match self.theme_mode {
                        ThemeMode::System => "Système",
                        ThemeMode::Dark => "Sombre",
                        ThemeMode::Light => "Clair",
                    })
                    .show_ui(ui, |ui| {
                        for (mode, label) in [
                            (ThemeMode::System, "Système"),
                            (ThemeMode::Dark, "Sombre"),
                            (ThemeMode::Light, "Clair"),
                        ] {
                            ui.selectable_value(&mut self.theme_mode, mode, label);
                        }
                    });
            });
        });

        ui.add_space(14.0);
        components::section_title(ui, "Journaux");
        components::group(ui, |ui| {
            ui.label(log_path_text());
            if ui.button("Ouvrir les journaux").clicked() {
                self.open_log_folder();
            }
        });

        if previous_settings
            != (
                self.timeout_seconds,
                self.backup_retention_count,
                self.theme_mode,
            )
        {
            self.persist_settings();
        }
    }
}

fn log_path_text() -> String {
    crate::logging::directory()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "Dossier de journaux indisponible".to_owned())
}
