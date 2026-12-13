//! The settings page and the player status texts it shows.

use crate::ui::*;

impl App {
    pub(crate) fn page_settings(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Settings").font(heavy(30.0)));
        ui.add_space(12.0);
        let mut s = self.settings.clone();
        let w = ui.available_width().min(860.0);
        ui.set_max_width(w);

        // Account
        section(ui, "Account");
        let me = self.me.clone().unwrap_or_default();
        let plan = if me.product.is_empty() { String::new() } else { format!("Spotify {}", capitalize(&me.product)) };
        setting_row(ui, &format!("Signed in as {}", me.display_name), &plan, |ui| {
            if pill(ui, "Log out", vec2(96.0, 34.0), true, false).clicked() {
                self.be.send(Cmd::Logout);
            }
        });

        // Developer app
        section(ui, "Spotify developer app");
        setting_row(
            ui,
            "Client ID",
            "Used for library, search and home. Changing it asks you to sign in to the new app.",
            |ui| {
                let ok = config::valid_client_id(self.client_id_input.trim())
                    && self.client_id_input.trim() != self.settings.client_id;
                if pill(ui, "Save", vec2(72.0, 34.0), ok, true).clicked() {
                    self.be.send(Cmd::SaveClientId(self.client_id_input.trim().to_owned()));
                }
                plain_field(ui, &mut self.client_id_input, "Client ID", 290.0);
            },
        );
        setting_row(ui, "Redirect URI", REDIRECT_URI, |ui| {
            if pill(ui, "Copy", vec2(72.0, 34.0), true, false).clicked() {
                ui.ctx().copy_text(REDIRECT_URI.to_owned());
            }
            if pill(ui, "Dashboard", vec2(104.0, 34.0), true, false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(config::DASHBOARD_URL));
            }
        });

        // Player
        section(ui, "Player");
        self.player_settings(ui);

        // Storage
        section(ui, "Storage");
        let sizes = self
            .cache_sizes
            .map(|c| {
                format!(
                    "Audio {} · Cover art {} · Library data {}",
                    fmt_bytes(c.audio),
                    fmt_bytes(c.images),
                    fmt_bytes(c.data)
                )
            })
            .unwrap_or_else(|| "Measuring…".into());
        setting_row(ui, "Cache", &sizes, |ui| {
            if pill(ui, "Clear cache", vec2(116.0, 34.0), true, false).clicked() {
                self.be.send(Cmd::ClearCache);
            }
        });
        setting_row(
            ui,
            "Audio cache limit",
            "Songs you've played are kept so replays start instantly and use less data.",
            |ui| {
                egui::ComboBox::from_id_salt("cachelimit")
                    .width(110.0)
                    .selected_text(format!("{} GB", s.audio_cache_gb))
                    .show_ui(ui, |ui| {
                        for g in [1, 2, 5, 10, 20] {
                            ui.selectable_value(&mut s.audio_cache_gb, g, format!("{g} GB"));
                        }
                    });
            },
        );

        // Shortcuts
        section(ui, "Keyboard shortcuts");
        for (k, d) in [
            ("Space", "Play / pause"),
            ("Ctrl + →  /  Ctrl + ←", "Next / previous track"),
            ("Alt + ←  /  Alt + →", "Back / forward (mouse side buttons too)"),
            ("Ctrl + K", "Search"),
            ("Double-click a song", "Play it; right-click for more"),
        ] {
            setting_row(ui, k, "", |ui| {
                ui.label(egui::RichText::new(d).color(DIM));
            });
        }

        section(ui, "Updates");
        self.update_settings(ui, &mut s);

        section(ui, "About");
        ui.label(
            egui::RichText::new(format!(
                "Resona {} · audio by Spotify Soloist{}",
                env!("CARGO_PKG_VERSION"),
                if self.engine.version.is_empty() { String::new() } else { format!(" {}", self.engine.version) }
            ))
            .color(DIMMER),
        );

        if s != self.settings {
            self.settings = s.clone();
            self.be.send(Cmd::ApplySettings(s));
        }
    }

    pub(crate) fn player_settings(&mut self, ui: &mut Ui) {
        let (status, col) = engine_status(&self.engine.state);
        setting_row(ui, "Status", status, |ui| {
            match &self.engine.state {
                EngineState::Failed(_) => {
                    if pill(ui, "Retry", vec2(80.0, 34.0), true, true).clicked() {
                        self.be.send(Cmd::RestartEngine);
                    }
                }
                EngineState::Ready | EngineState::Unpaired => {
                    if pill(ui, "Restart", vec2(88.0, 34.0), true, false).clicked() {
                        self.be.send(Cmd::RestartEngine);
                    }
                }
                _ => {}
            }
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, 34.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, col);
        });
        let has_key = self.settings.soloist_key;
        setting_row(
            ui,
            "Soloist key",
            if has_key {
                "Saved. Soloist keeps it on this PC; Resona never stores or sends it anywhere."
            } else {
                "Spotify's player needs a key from your developer account (Premium). Create one, paste it here."
            },
            |ui| {
                let ok = self.key_input.trim().len() >= 16;
                if pill(ui, "Save", vec2(72.0, 34.0), ok, true).clicked() {
                    self.be.send(Cmd::SaveSoloistKey(self.key_input.trim().to_owned()));
                    self.key_input.clear();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.key_input)
                        .password(true)
                        .hint_text(if has_key { "Replace key" } else { "Paste key" })
                        .desired_width(220.0)
                        .margin(Margin::symmetric(10, 8)),
                );
                if pill(ui, "Get key", vec2(88.0, 34.0), true, false).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(config::SOLOIST_KEY_URL));
                }
            },
        );
        setting_row(
            ui,
            "Pair with your account",
            "Once: open Spotify on your phone or PC, tap the devices icon and pick \"Resona\". Re-pair to switch accounts.",
            |ui| {
                let can = has_key && !matches!(self.engine.state, EngineState::Downloading | EngineState::Starting);
                if pill(ui, "Re-pair", vec2(88.0, 34.0), can, false).clicked() {
                    self.be.send(Cmd::Repair);
                }
            },
        );
        setting_row(
            ui,
            "Player updates",
            "Spotify's player build expires every 90 days; Resona downloads a fresh one from Spotify automatically.",
            |ui| {
                let can = has_key && !matches!(self.engine.state, EngineState::Downloading | EngineState::Starting);
                if pill(ui, "Update now", vec2(112.0, 34.0), can, false).clicked() {
                    self.be.send(Cmd::UpdateEngine);
                }
            },
        );
    }
}

pub(crate) fn engine_status(s: &EngineState) -> (&str, Color32) {
    match s {
        EngineState::Off => ("Not running", DIMMER),
        EngineState::NeedKey => ("Needs your Soloist key", DANGER),
        EngineState::Downloading => ("Downloading Spotify Soloist…", ACCENT),
        EngineState::Starting => ("Starting…", ACCENT),
        EngineState::Unpaired => ("Waiting for you to pick \"Resona\" in a Spotify app", ACCENT),
        EngineState::Ready => ("Ready", Color32::from_rgb(0x7F, 0xD1, 0x9B)),
        EngineState::Failed(e) => (e.as_str(), DANGER),
    }
}

pub(crate) fn device_status(s: &EngineState, playing: bool) -> (&'static str, Color32) {
    match s {
        EngineState::Ready if playing => ("Playing on this PC", GOOD),
        EngineState::Ready => ("Ready to play", GOOD),
        EngineState::NeedKey => ("Add your Soloist key", DANGER),
        EngineState::Downloading => ("Downloading the player…", ACCENT_HOT),
        EngineState::Starting => ("Starting the player…", ACCENT_HOT),
        EngineState::Unpaired => ("Pick \"Resona\" in Spotify", ACCENT_HOT),
        EngineState::Failed(_) => ("Player stopped", DANGER),
        EngineState::Off => ("Player off", DIMMER),
    }
}

pub(crate) fn engine_help(s: &EngineState) -> String {
    match s {
        EngineState::NeedKey => "Spotify's player needs your Soloist key. Click to open Settings.".into(),
        EngineState::Unpaired => {
            "One-time step: open Spotify on your phone or PC, tap the devices icon and pick \"Resona\".".into()
        }
        EngineState::Failed(e) => format!("{e}\nClick to open Settings."),
        _ => "Player settings".into(),
    }
}

pub(crate) fn idle_message(s: &EngineState) -> &'static str {
    match s {
        EngineState::NeedKey => "Add your Soloist key in Settings to play music.",
        EngineState::Unpaired => {
            "One-time step: open Spotify on your phone or PC, tap the devices icon and pick \"Resona\"."
        }
        EngineState::Downloading | EngineState::Starting => "The player is starting…",
        EngineState::Failed(_) => "The player stopped. Check Settings.",
        _ => "Pick a song to start listening.",
    }
}

pub(crate) fn section(ui: &mut Ui, title: &str) {
    ui.add_space(18.0);
    ui.label(egui::RichText::new(title).font(semi(17.0)));
    ui.add_space(4.0);
}

pub(crate) fn setting_row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_min_height(52.0);
        ui.vertical(|ui| {
            ui.set_max_width(w * 0.5);
            ui.add_space(6.0);
            ui.label(egui::RichText::new(title).font(body(14.5)).color(TEXT));
            if !desc.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(desc).font(body(12.5)).color(DIM)).wrap());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| control(ui));
    });
    let r = ui.min_rect();
    ui.painter().hline(r.left()..=r.left() + w, ui.cursor().top() + 2.0, Stroke::new(1.0, LINE));
    ui.add_space(4.0);
}

pub(crate) fn fmt_bytes(b: u64) -> String {
    let mb = b as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else if mb >= 1.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{} KB", b / 1024)
    }
}
