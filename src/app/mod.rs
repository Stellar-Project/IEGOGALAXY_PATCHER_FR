mod about_page;
mod components;
mod install_page;
mod sdcard;
mod settings_page;

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui::{self, RichText, Vec2};
use jiff::Zoned;

use crate::{
    config::{self, AppSettings, ThemeMode},
    installer::{self, InstallLayout, InstallPhase, InstallProgress, InstallSpec},
    logging, manifest,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const SESSION_LOG_LIMIT: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Game {
    BigBang,
    Supernova,
}

impl Game {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::BigBang => "Big Bang",
            Self::Supernova => "Supernova",
        }
    }

    pub(crate) fn title_id(self) -> &'static str {
        match self {
            Self::BigBang => "000400000010BA00",
            Self::Supernova => "000400000010BB00",
        }
    }

    pub(crate) fn default_url(self) -> &'static str {
        match self {
            Self::BigBang => "https://download.iegogalaxy.fr/latest/patch/patch_bigbang_fr.zip",
            Self::Supernova => "https://download.iegogalaxy.fr/latest/patch/patch_supernova_fr.zip",
        }
    }

    fn setting_key(self) -> &'static str {
        match self {
            Self::BigBang => "bigbang",
            Self::Supernova => "supernova",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DestinationKind {
    Citra,
    Azahar,
    SdCard,
    Custom,
}

impl DestinationKind {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Citra => "Citra",
            Self::Azahar => "Azahar",
            Self::SdCard => "Carte SD 3DS",
            Self::Custom => "Dossier personnalisé",
        }
    }

    fn setting_key(self) -> &'static str {
        match self {
            Self::Citra => "citra",
            Self::Azahar => "azahar",
            Self::SdCard => "sd",
            Self::Custom => "custom",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "citra" => Self::Citra,
            "azahar" => Self::Azahar,
            "sd" => Self::SdCard,
            _ => Self::Custom,
        }
    }

    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Citra | Self::Azahar => "Sélectionnez le dossier de mods de l’émulateur.",
            Self::SdCard => "Sélectionnez la racine de la carte SD préparée avec Luma.",
            Self::Custom => "Sélectionnez le dossier où installer le patch.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Installer,
    Settings,
    About,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Installer => "Installation",
            Self::Settings => "Paramètres",
            Self::About => "À propos",
        }
    }
}

enum WorkerMessage {
    Progress(InstallProgress),
    Finished(Result<(), String>),
}

pub(crate) struct PatcherApp {
    page: Page,
    pub(super) game: Game,
    pub(super) destination_kind: DestinationKind,
    pub(super) patch_version: String,
    pub(super) download_url: String,
    pub(super) expected_sha256: String,
    pub(super) destination: String,
    pub(super) timeout_seconds: u64,
    pub(super) backup_retention_count: usize,
    pub(super) theme_mode: ThemeMode,
    pub(super) status: String,
    pub(super) progress: f32,
    pub(super) current_phase: Option<InstallPhase>,
    pub(super) downloaded_bytes: u64,
    pub(super) total_bytes: Option<u64>,
    last_speed_sample: Option<(Instant, u64)>,
    pub(super) download_speed: f64,
    pub(super) form_snapshot: Option<(String, String, String, String)>,
    pub(super) is_busy: bool,
    is_restoring: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    receiver: Option<Receiver<WorkerMessage>>,
    manifest_receiver: Option<Receiver<Result<manifest::PatchEntry, String>>>,
    install_confirmation: bool,
    restore_confirmation: bool,
    pub(super) last_error: Option<String>,
    pub(super) log_lines: VecDeque<String>,
}

impl PatcherApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = config::load();
        let game = if settings.game == "supernova" {
            Game::Supernova
        } else {
            Game::BigBang
        };
        let timeout_seconds = if [30, 60, 120, 300].contains(&settings.timeout_seconds) {
            settings.timeout_seconds
        } else {
            60
        };
        let backup_retention_count =
            if [1, 3, 5, usize::MAX].contains(&settings.backup_retention_count) {
                settings.backup_retention_count
            } else {
                3
            };
        let download_url = if settings
            .download_url
            .contains("iegogalaxy.fr/downloads/patch/latest")
        {
            game.default_url().to_owned()
        } else {
            settings.download_url
        };
        let patch_version = if settings.patch_version == "latest" {
            "1.0".to_owned()
        } else {
            settings.patch_version
        };

        let mut app = Self {
            page: Page::Installer,
            game,
            destination_kind: DestinationKind::from_key(&settings.destination_kind),
            patch_version,
            download_url,
            expected_sha256: settings.expected_sha256,
            destination: settings.destination,
            timeout_seconds,
            backup_retention_count,
            theme_mode: ThemeMode::from_key(&settings.theme_mode),
            status: "Prêt".to_owned(),
            progress: 0.0,
            current_phase: None,
            downloaded_bytes: 0,
            total_bytes: None,
            last_speed_sample: None,
            download_speed: 0.0,
            form_snapshot: None,
            is_busy: false,
            is_restoring: false,
            cancel_flag: None,
            receiver: None,
            manifest_receiver: None,
            install_confirmation: false,
            restore_confirmation: false,
            last_error: None,
            log_lines: VecDeque::new(),
        };
        app.push_log("Patcher démarré.");
        apply_theme(&cc.egui_ctx, app.theme_mode);
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Visible(true));
        cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        app.request_manifest();
        app
    }

    fn request_manifest(&mut self) {
        if self.manifest_receiver.is_some() {
            return;
        }
        let game = self.game;
        let (sender, receiver) = mpsc::channel();
        self.manifest_receiver = Some(receiver);
        self.status = "Chargement du manifeste signé…".to_owned();
        thread::spawn(move || {
            let _ = sender.send(manifest::fetch_patch(game.setting_key()));
        });
    }

    fn update_manifest(&mut self) {
        let Some(receiver) = self.manifest_receiver.as_ref() else {
            return;
        };
        let message = receiver.try_recv().ok();
        if let Some(result) = message {
            self.manifest_receiver = None;
            match result {
                Ok(entry) => {
                    self.patch_version = entry.version;
                    self.download_url = entry.url;
                    self.expected_sha256 = entry.sha256;
                    self.status = "Manifeste signé chargé.".to_owned();
                    self.push_log("Manifeste officiel vérifié et chargé.");
                    self.persist_settings();
                }
                Err(error) => {
                    self.status = format!("Manifeste non chargé : {error}");
                    self.push_log(format!("Manifeste non chargé : {error}"));
                }
            }
        }
    }

    pub(super) fn persist_settings(&self) {
        config::save(&AppSettings {
            game: self.game.setting_key().to_owned(),
            patch_version: self.patch_version.clone(),
            download_url: self.download_url.clone(),
            expected_sha256: self.expected_sha256.clone(),
            destination: self.destination.clone(),
            destination_kind: self.destination_kind.setting_key().to_owned(),
            timeout_seconds: self.timeout_seconds,
            backup_retention_count: self.backup_retention_count,
            theme_mode: self.theme_mode.key().to_owned(),
        });
    }

    pub(super) fn push_log(&mut self, message: impl Into<String>) {
        let line = format!(
            "[{}] {}",
            Zoned::now().strftime("%Y-%m-%d %H:%M:%S"),
            message.into()
        );
        self.log_lines.push_back(line.clone());
        while self.log_lines.len() > SESSION_LOG_LIMIT {
            self.log_lines.pop_front();
        }
        logging::append(&line);
    }

    fn update_worker(&mut self) {
        let Some(receiver) = self.receiver.as_ref() else {
            return;
        };
        let messages: Vec<_> = receiver.try_iter().collect();
        let mut finished = false;
        for message in messages {
            match message {
                WorkerMessage::Progress(progress) => self.update_progress(progress),
                WorkerMessage::Finished(result) => {
                    self.is_busy = false;
                    self.cancel_flag = None;
                    finished = true;
                    match result {
                        Ok(()) => {
                            self.current_phase = Some(InstallPhase::Completed);
                            self.progress = 1.0;
                            if self.is_restoring {
                                self.status = "Sauvegarde restaurée.".to_owned();
                                self.push_log("Restauration terminée.");
                            } else {
                                self.status = "Patch installé.".to_owned();
                                self.push_log("Installation terminée.");
                            }
                        }
                        Err(error) => {
                            self.status = error.clone();
                            if error != "Installation annulée." {
                                self.last_error = Some(error.clone());
                                self.push_log(format!("Erreur : {error}"));
                            } else {
                                self.push_log("Installation annulée.");
                            }
                        }
                    }
                }
            }
        }
        if finished {
            self.receiver = None;
            self.persist_settings();
        }
    }

    fn update_progress(&mut self, update: InstallProgress) {
        self.status = update.message.clone();
        if update.phase == InstallPhase::Downloading {
            self.downloaded_bytes = update.downloaded_bytes;
            self.total_bytes = update.total_bytes;
            let now = Instant::now();
            if let Some((sample_time, sample_bytes)) = self.last_speed_sample
                && now.duration_since(sample_time) >= Duration::from_millis(500)
            {
                let elapsed = now.duration_since(sample_time).as_secs_f64();
                self.download_speed =
                    update.downloaded_bytes.saturating_sub(sample_bytes) as f64 / elapsed;
                self.last_speed_sample = Some((now, update.downloaded_bytes));
            } else if self.last_speed_sample.is_none() {
                self.last_speed_sample = Some((now, update.downloaded_bytes));
            }
            self.progress = update
                .total_bytes
                .filter(|total| *total > 0)
                .map_or(0.0, |total| {
                    (update.downloaded_bytes as f32 / total as f32).clamp(0.0, 1.0)
                });
        }
        if self.current_phase != Some(update.phase) {
            self.current_phase = Some(update.phase);
            self.push_log(update.message);
        }
        if update.phase == InstallPhase::Completed {
            self.progress = 1.0;
        }
    }

    fn validate_form(&mut self) -> bool {
        if self.destination.trim().is_empty() {
            self.status = "Sélectionnez le dossier de destination.".to_owned();
            return false;
        }
        if !self.download_url.trim().starts_with("https://") {
            self.status = "L’adresse du patch doit utiliser HTTPS.".to_owned();
            return false;
        }
        if !components::valid_sha256(&self.expected_sha256) {
            self.status = "Saisissez le SHA-256 officiel de l’archive.".to_owned();
            return false;
        }
        if self.patch_version.trim().is_empty() {
            self.status = "Indiquez la version du patch.".to_owned();
            return false;
        }
        true
    }

    fn request_install(&mut self) {
        if !self.is_busy && self.validate_form() {
            self.install_confirmation = true;
        }
    }

    fn effective_install_path(&self) -> PathBuf {
        installer::content_path(&self.install_layout(), Path::new(self.destination.trim()))
            .unwrap_or_else(|_| PathBuf::from(self.destination.trim()))
    }

    fn install_layout(&self) -> InstallLayout {
        match self.destination_kind {
            DestinationKind::SdCard => InstallLayout::SdCard {
                title_id: self.game.title_id().to_owned(),
            },
            _ => InstallLayout::ModsDir {
                title_id: self.game.title_id().to_owned(),
            },
        }
    }

    fn start_install(&mut self) {
        self.install_confirmation = false;
        let spec = InstallSpec {
            url: self.download_url.trim().to_owned(),
            expected_sha256: self.expected_sha256.trim().to_owned(),
            patch_version: self.patch_version.trim().to_owned(),
            destination: PathBuf::from(self.destination.trim()),
            layout: self.install_layout(),
            timeout_seconds: self.timeout_seconds,
            backup_retention_count: self.backup_retention_count,
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (sender, receiver) = mpsc::channel();
        self.is_busy = true;
        self.is_restoring = false;
        self.progress = 0.0;
        self.current_phase = None;
        self.downloaded_bytes = 0;
        self.total_bytes = None;
        self.last_speed_sample = None;
        self.download_speed = 0.0;
        self.last_error = None;
        self.status = "Préparation…".to_owned();
        self.cancel_flag = Some(cancelled);
        self.receiver = Some(receiver);
        self.push_log(format!(
            "Installation de {} v{}.",
            self.game.label(),
            self.patch_version
        ));
        thread::spawn(move || {
            let result = installer::install(&spec, &worker_cancelled, |progress| {
                let _ = sender.send(WorkerMessage::Progress(progress));
            })
            .map_err(|error| error.to_string());
            let _ = sender.send(WorkerMessage::Finished(result));
        });
    }

    fn request_restore(&mut self) {
        if !self.destination.trim().is_empty() {
            self.restore_confirmation = true;
        }
    }

    fn restore_latest(&mut self) {
        self.restore_confirmation = false;
        let destination = self.effective_install_path();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (sender, receiver) = mpsc::channel();
        self.is_busy = true;
        self.is_restoring = true;
        self.current_phase = None;
        self.status = "Restauration…".to_owned();
        self.cancel_flag = Some(cancelled);
        self.receiver = Some(receiver);
        thread::spawn(move || {
            let result =
                installer::restore_latest_backup(&destination, &worker_cancelled, |progress| {
                    let _ = sender.send(WorkerMessage::Progress(progress));
                })
                .map_err(|error| error.to_string());
            let _ = sender.send(WorkerMessage::Finished(result));
        });
    }

    pub(super) fn choose_destination(&mut self) {
        let title = if self.destination_kind == DestinationKind::SdCard {
            "Choisir la racine de la carte SD"
        } else {
            "Choisir le dossier de mods"
        };
        if let Some(path) = rfd::FileDialog::new().set_title(title).pick_folder() {
            self.destination = path.display().to_string();
            self.persist_settings();
            self.push_log(format!("Dossier choisi : {}", self.destination));
        }
    }

    pub(super) fn set_destination_kind(&mut self, kind: DestinationKind) {
        if self.destination_kind == kind {
            return;
        }
        self.destination_kind = kind;
        if matches!(kind, DestinationKind::Citra | DestinationKind::Azahar)
            && let Some(path) = components::emulator_mod_path(kind, self.game)
        {
            self.destination = path.display().to_string();
            self.status = if path.exists() {
                format!("Dossier {} détecté.", kind.label())
            } else {
                "Vérifiez le chemin proposé.".to_owned()
            };
        }
        if kind == DestinationKind::SdCard {
            let cards = sdcard::detect_sd_cards();
            self.destination = match cards.as_slice() {
                [card] => card.display().to_string(),
                _ => String::new(),
            };
            self.status = match cards.len() {
                0 => "Sélectionnez la racine de la carte SD.".to_owned(),
                1 => format!("Carte SD détectée : {}", self.destination),
                count => format!("{count} cartes SD détectées, sélectionnez-en une."),
            };
        }
        self.persist_settings();
    }

    pub(super) fn set_game(&mut self, game: Game) {
        if self.game == game {
            return;
        }
        if self.download_url == self.game.default_url() {
            self.download_url = game.default_url().to_owned();
        }
        self.game = game;
        if matches!(
            self.destination_kind,
            DestinationKind::Citra | DestinationKind::Azahar
        ) && let Some(path) = components::emulator_mod_path(self.destination_kind, game)
        {
            self.destination = path.display().to_string();
        }
        self.persist_settings();
    }

    pub(super) fn open_log_folder(&mut self) {
        let Some(path) = logging::directory() else {
            self.status = "Dossier de journaux indisponible.".to_owned();
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&path) {
            self.status = format!("Impossible de créer le dossier : {error}");
            return;
        }
        if let Err(error) = open_folder(&path) {
            self.status = format!("Impossible d’ouvrir le dossier : {error}");
        }
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("IEGO Galaxy Patcher");
            ui.label(RichText::new(format!("v{APP_VERSION}")).weak());
            ui.add_space((ui.available_width() - 260.0).max(0.0));
            for page in [Page::Installer, Page::Settings, Page::About] {
                if ui
                    .add_enabled(
                        !self.is_busy,
                        egui::Button::new(page.label()).min_size(Vec2::new(76.0, 30.0)),
                    )
                    .clicked()
                {
                    self.page = page;
                }
            }
        });
    }

    fn confirm_dialogs(&mut self, ctx: &egui::Context) {
        if self.install_confirmation {
            egui::Window::new("Confirmer l’installation")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.heading(format!(
                        "{} · version {}",
                        self.game.label(),
                        self.patch_version
                    ));
                    ui.label("Dossier cible :");
                    ui.label(self.effective_install_path().display().to_string());
                    ui.add_space(8.0);
                    ui.label("Une installation existante sera sauvegardée avant remplacement.");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Confirmer").clicked() {
                            self.start_install();
                        }
                        if ui.button("Annuler").clicked() {
                            self.install_confirmation = false;
                        }
                    });
                });
        }

        if self.restore_confirmation {
            egui::Window::new("Restaurer la sauvegarde")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("La dernière sauvegarde remplacera le dossier actuel.");
                    ui.label("Le dossier actuel sera conservé comme sauvegarde de sécurité.");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Restaurer").clicked() {
                            self.restore_latest();
                        }
                        if ui.button("Annuler").clicked() {
                            self.restore_confirmation = false;
                        }
                    });
                });
        }
    }
}

impl eframe::App for PatcherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_worker();
        self.update_manifest();
        apply_theme(ctx, self.theme_mode);
        if self.is_busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        egui::TopBottomPanel::top("app_header").show(ctx, |ui| self.draw_header(ui));
        egui::CentralPanel::default().show(ctx, |ui| match self.page {
            Page::Installer => self.draw_installer(ui),
            Page::Settings => self.draw_settings(ui),
            Page::About => self.draw_about(ui),
        });
        self.confirm_dialogs(ctx);
    }
}

fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let dark = match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_prefers_dark(),
    };
    ctx.set_visuals(if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    });
}

fn system_prefers_dark() -> bool {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "(Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize').AppsUseLightTheme",
            ])
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|value| value.trim() == "0")
            .unwrap_or(true)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .ok()
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .eq_ignore_ascii_case("dark")
            })
            .unwrap_or(true)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(theme) = std::env::var("GTK_THEME") {
            return theme.to_ascii_lowercase().contains("dark");
        }
        std::env::var("COLORFGBG")
            .map(|value| value.rsplit(';').next() == Some("0"))
            .unwrap_or(true)
    }
}

fn open_folder(path: &Path) -> std::io::Result<std::process::Child> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()
    }
}
