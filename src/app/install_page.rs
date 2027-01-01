use std::path::Path;

use eframe::egui::{self, RichText};

use crate::installer::{self, InstallPhase};

use super::{
    DestinationKind, Game, PatcherApp,
    components::{self, accent_button},
};

impl PatcherApp {
    pub(super) fn draw_installer(&mut self, ui: &mut egui::Ui) {
        ui.heading("Installation du patch");
        components::muted(
            ui,
            "Inazuma Eleven GO Galaxy · traduction française · Big Bang et Supernova",
        );
        ui.add_space(16.0);

        components::section_title(ui, "Version du jeu");
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.is_busy, |ui| {
                    let previous_game = self.game;
                    let mut selected_game = self.game;
                    ui.radio_value(&mut selected_game, Game::BigBang, Game::BigBang.label());
                    ui.radio_value(&mut selected_game, Game::Supernova, Game::Supernova.label());
                    if selected_game != previous_game {
                        self.set_game(selected_game);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    components::muted(ui, format!("Title ID : {}", self.game.title_id()));
                });
            });
        });

        ui.add_space(10.0);
        components::section_title(ui, "Dossier d’installation");
        ui.group(|ui| {
            ui.add_enabled_ui(!self.is_busy, |ui| {
                let mut kind = self.destination_kind;
                egui::ComboBox::from_id_salt("destination_kind")
                    .selected_text(kind.label())
                    .show_ui(ui, |ui| {
                        for option in [
                            DestinationKind::Citra,
                            DestinationKind::Azahar,
                            DestinationKind::SdCard,
                            DestinationKind::Custom,
                        ] {
                            ui.selectable_value(&mut kind, option, option.label());
                        }
                    });
                if kind != self.destination_kind {
                    self.set_destination_kind(kind);
                }

                ui.add_space(6.0);
                components::muted(ui, self.destination_kind.hint());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.destination)
                            .desired_width(ui.available_width() - 112.0)
                            .hint_text("Chemin du dossier"),
                    );
                    if ui.button("Parcourir…").clicked() {
                        self.choose_destination();
                    }
                });
                if !self.destination.is_empty() {
                    if let Some(version) = installer::installed_version(
                        &self.install_layout(),
                        Path::new(&self.destination),
                    ) {
                        ui.label(format!("Patch installé : v{version}"));
                    } else if Path::new(&self.destination).exists() {
                        components::muted(
                            ui,
                            "Le dossier existe. La version du patch n’est pas identifiée.",
                        );
                    }
                }
            });
        });

        ui.add_space(10.0);
        components::section_title(ui, "Archive et intégrité");
        ui.add_enabled_ui(!self.is_busy, |ui| {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Version du patch");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.patch_version).desired_width(140.0),
                    );
                });
                ui.add_space(6.0);
                ui.label("URL HTTPS");
                ui.add(
                    egui::TextEdit::singleline(&mut self.download_url).desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.label("SHA-256 officiel");
                ui.add(
                    egui::TextEdit::singleline(&mut self.expected_sha256)
                        .desired_width(f32::INFINITY)
                        .hint_text("64 caractères hexadécimaux"),
                );
                components::muted(ui, "Le hash est vérifié avant toute extraction.");
            });
        });

        ui.add_space(12.0);
        self.draw_progress(ui);

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.is_busy, accent_button("Installer le patch"))
                .clicked()
            {
                self.request_install();
            }
            if ui
                .add_enabled(self.is_busy, egui::Button::new("Annuler"))
                .clicked()
                && let Some(flag) = &self.cancel_flag
            {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                self.status = "Annulation demandée…".to_owned();
            }

            let backups = installer::available_backups(&self.effective_install_path()).len();
            if ui
                .add_enabled(
                    !self.is_busy && backups > 0,
                    egui::Button::new(if backups > 0 {
                        format!("Restaurer ({backups})")
                    } else {
                        "Restaurer".to_owned()
                    }),
                )
                .clicked()
            {
                self.request_restore();
            }
        });

        if let Some(error) = &self.last_error {
            ui.add_space(8.0);
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        ui.add_space(10.0);
        egui::CollapsingHeader::new("Journal")
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(120.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.log_lines {
                            ui.label(RichText::new(line).monospace().size(11.0));
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.small_button("Ouvrir les journaux").clicked() {
                        self.open_log_folder();
                    }
                    if ui.small_button("Copier").clicked() {
                        let text = self
                            .log_lines
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }
                });
            });

        self.persist_settings_if_form_changed();
    }

    fn draw_progress(&self, ui: &mut egui::Ui) {
        components::group(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(phase) = self.current_phase {
                    ui.label(components::phase_label(phase));
                }
                ui.label(&self.status);
            });
            if self.is_busy && self.current_phase == Some(InstallPhase::Downloading) {
                if self.total_bytes.is_some_and(|total| total > 0) {
                    ui.add(egui::ProgressBar::new(self.progress).show_percentage());
                } else {
                    ui.add(egui::ProgressBar::new(0.35).animate(true));
                }
                let detail = match self.total_bytes {
                    Some(total) if total > 0 => {
                        let eta = if self.download_speed > 0.0 {
                            format!(
                                " · {} restant",
                                components::format_duration(
                                    total.saturating_sub(self.downloaded_bytes) as f64
                                        / self.download_speed
                                )
                            )
                        } else {
                            String::new()
                        };
                        format!(
                            "{} sur {} · {}/s{}",
                            components::format_bytes(self.downloaded_bytes),
                            components::format_bytes(total),
                            components::format_bytes(self.download_speed as u64),
                            eta
                        )
                    }
                    _ => format!(
                        "{} reçus · {}/s",
                        components::format_bytes(self.downloaded_bytes),
                        components::format_bytes(self.download_speed as u64)
                    ),
                };
                components::muted(ui, detail);
            } else if self.is_busy {
                ui.add(egui::ProgressBar::new(0.35).animate(true));
            } else {
                ui.add(egui::ProgressBar::new(self.progress));
            }
        });
    }

    fn persist_settings_if_form_changed(&mut self) {
        let current = (
            self.patch_version.clone(),
            self.download_url.clone(),
            self.expected_sha256.clone(),
            self.destination.clone(),
        );
        if self.form_snapshot.as_ref() != Some(&current) {
            self.persist_settings();
            self.form_snapshot = Some(current);
        }
    }
}
