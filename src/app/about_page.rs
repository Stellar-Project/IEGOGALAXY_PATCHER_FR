use eframe::egui::{self, RichText};

use super::{APP_VERSION, PatcherApp, components};

impl PatcherApp {
    pub(super) fn draw_about(&self, ui: &mut egui::Ui) {
        ui.heading("À propos");
        components::muted(
            ui,
            format!("IEGO Galaxy Patcher FR · version {APP_VERSION}"),
        );
        ui.add_space(16.0);

        components::group(ui, |ui| {
            ui.label(RichText::new("Inazuma Eleven GO Galaxy").heading().strong());
            ui.add_space(6.0);
            ui.label(
                "Patcher communautaire pour installer la traduction française sur une installation Citra, Azahar ou une carte SD Luma.",
            );
            ui.add_space(8.0);
            ui.hyperlink_to("iegogalaxy.fr", "https://iegogalaxy.fr/");
            ui.hyperlink_to(
                "Code source",
                "https://github.com/Stellar-Project/IEGOGALAXY_PATCHER_FR",
            );
        });

        ui.add_space(12.0);
        components::group(ui, |ui| {
            ui.label("L’archive est vérifiée par SHA-256 avant son extraction.");
            ui.label("Le patcher ne modifie pas la ROM du jeu.");
        });
    }
}
