//! The settings page: tabs of grouped settings, including the shortcut editor, and the
//! player status texts shown elsewhere.

use crate::ui::*;

/// The settings page's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    Account,
    Playback,
    Shortcuts,
    Updates,
    Storage,
    About,
}

impl SettingsTab {
    const ALL: [SettingsTab; 6] = [
        SettingsTab::Account,
        SettingsTab::Playback,
        SettingsTab::Shortcuts,
        SettingsTab::Updates,
        SettingsTab::Storage,
        SettingsTab::About,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::Account => "Account",
            SettingsTab::Playback => "Playback",
            SettingsTab::Shortcuts => "Shortcuts",
            SettingsTab::Updates => "Updates",
            SettingsTab::Storage => "Storage",
            SettingsTab::About => "About",
        }
    }
}

const REPO_URL: &str = "https://github.com/n-xsi/resona";

impl App {
    pub(crate) fn page_settings(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Settings").font(heavy(30.0)));
        ui.add_space(16.0);
        let w = ui.available_width().min(860.0);
        ui.set_max_width(w);
        self.settings_tabs(ui);
        ui.add_space(20.0);
        if self.settings_tab != SettingsTab::Shortcuts {
            self.recording = None;
        }

        let mut s = self.settings.clone();
        match self.settings_tab {
            SettingsTab::Account => self.account_settings(ui),
            SettingsTab::Playback => self.playback_settings(ui, &mut s),
            SettingsTab::Shortcuts => self.shortcut_settings(ui),
            SettingsTab::Updates => card(ui, "", |ui| self.update_settings(ui, &mut s)),
            SettingsTab::Storage => self.storage_settings(ui, &mut s),
            SettingsTab::About => self.about(ui),
        }
        ui.add_space(24.0);
        if s != self.settings {
            self.settings = s.clone();
            self.be.send(Cmd::ApplySettings(s));
        }
    }

    fn settings_tabs(&mut self, ui: &mut Ui) {
        let labels: Vec<&str> = SettingsTab::ALL.iter().map(|t| t.label()).collect();
        let cur = SettingsTab::ALL.iter().position(|t| *t == self.settings_tab).unwrap_or(0);
        if let Some(i) = chip_row(ui, &labels, cur, "settings-tab") {
            self.settings_tab = SettingsTab::ALL[i];
        }
    }

    fn account_settings(&mut self, ui: &mut Ui) {
        let me = self.me.clone().unwrap_or_default();
        card(ui, "Spotify account", |ui| {
            let plan =
                if me.product.is_empty() { String::new() } else { format!("Spotify {}", capitalize(&me.product)) };
            let name = if me.display_name.is_empty() { "Signed in".to_owned() } else { me.display_name.clone() };
            setting_row(ui, &name, &plan, |ui| {
                if pill(ui, "Log out", vec2(96.0, 34.0), true, false).clicked() {
                    self.be.send(Cmd::Logout);
                }
            });
            let (title, desc) = match self.desktop {
                DesktopState::On => ("Spotify's home page", "Connected: its shelves, playlists, banners and lyrics."),
                DesktopState::Waiting => ("Spotify's home page", "Finish signing in in your browser."),
                DesktopState::Off => ("Spotify's home page", CONNECT_INFO),
            };
            setting_row(ui, title, desc, |ui| self.connect_button(ui));
        });
        card(ui, "Spotify developer app", |ui| {
            setting_row(
                ui,
                "Client ID",
                "Used for your library, search and home. Changing it asks you to sign in to the new app.",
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
        });
    }

    fn playback_settings(&mut self, ui: &mut Ui, s: &mut config::Settings) {
        card(ui, "Player", |ui| self.player_settings(ui));
        card(ui, "Listening", |ui| {
            setting_row(
                ui,
                "Radio",
                "After a song you play on its own (from Home or Search), keep playing similar songs.",
                |ui| {
                    toggle(ui, &mut s.radio, "radio");
                },
            );
            setting_row(
                ui,
                "Audio quality",
                "Spotify sets the streaming quality; with Premium it streams lossless, up to 24-bit/44.1 kHz. \
                 Local FLAC, ALAC and WAV files always play in full quality.",
                |_| {},
            );
        });
    }

    fn storage_settings(&mut self, ui: &mut Ui, s: &mut config::Settings) {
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
        card(ui, "", |ui| {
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
        });
    }

    fn about(&mut self, ui: &mut Ui) {
        card(ui, "", |ui| {
            let soloist = if self.engine.version.is_empty() {
                "Audio by Spotify Soloist".to_owned()
            } else {
                format!("Audio by Spotify Soloist {}", self.engine.version)
            };
            setting_row(ui, &format!("Resona {}", crate::update::VERSION), &soloist, |ui| {
                if pill(ui, "Source code", vec2(112.0, 34.0), true, false).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(REPO_URL));
                }
            });
            setting_row(ui, "Found a problem?", "Report it on GitHub; the log helps a lot.", |ui| {
                if pill(ui, "Report", vec2(84.0, 34.0), true, false).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{REPO_URL}/issues/new")));
                }
                if pill(ui, "Open log folder", vec2(132.0, 34.0), true, false).clicked() {
                    let _ = std::process::Command::new("explorer").arg(config::cache_root()).spawn();
                }
            });
            setting_row(ui, "License", "MIT. Resona is not affiliated with or endorsed by Spotify.", |_| {});
        });
    }

    /// Shortcut editor: click a key to record a new one.
    fn shortcut_settings(&mut self, ui: &mut Ui) {
        self.record_shortcut(ui);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Click a shortcut, then press the new keys. Esc cancels, Backspace removes it.")
                    .font(body(13.0))
                    .color(DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let any = !self.keybinds.all_default();
                if pill(ui, "Reset all", vec2(96.0, 32.0), any, false).clicked() {
                    self.keybinds = Keybinds::default();
                    self.keybinds.save();
                    self.recording = None;
                }
            });
        });
        ui.add_space(14.0);
        for group in ["Playback", "Volume", "Navigation"] {
            card(ui, group, |ui| {
                for a in Action::ALL.into_iter().filter(|a| a.group() == group) {
                    setting_row(ui, a.label(), "", |ui| self.shortcut_control(ui, a));
                }
            });
        }
        card(ui, "Always on", |ui| {
            for (k, d) in [
                ("Esc", "Leave the full-screen player"),
                ("Mouse side buttons", "Go back / forward"),
                ("Double-click a song", "Play it; right-click for more"),
            ] {
                setting_row(ui, d, "", |ui| {
                    key_chip(ui, k, false, false, Id::unique(("fixed-key", k)));
                });
            }
        });
    }

    fn shortcut_control(&mut self, ui: &mut Ui, a: Action) {
        if !self.keybinds.is_default(a) {
            let r = ui
                .add(egui::Button::new(egui::RichText::new("Reset").font(body(12.5)).color(DIM)).frame(false))
                .on_hover_cursor(CursorIcon::PointingHand);
            if r.clicked() {
                if let Some(other) = self.keybinds.reset(a) {
                    self.toasts.push((format!("Removed from \"{}\"", other.label()), Instant::now()));
                }
                self.keybinds.save();
            }
            ui.add_space(6.0);
        }
        let recording = self.recording == Some(a);
        let text = match (recording, self.keybinds.get(a)) {
            (true, _) => "Press keys…".to_owned(),
            (false, Some(b)) => b.text(),
            (false, None) => "Not set".to_owned(),
        };
        let unset = !recording && self.keybinds.get(a).is_none();
        if key_chip(ui, &text, recording, unset, Id::unique(("key", a.label()))).clicked() {
            self.recording = if recording { None } else { Some(a) };
        }
    }

    /// While recording, the next key press (with its modifiers) becomes the shortcut.
    fn record_shortcut(&mut self, ui: &mut Ui) {
        let Some(a) = self.recording else { return };
        let pressed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, mods)) = pressed else { return };
        // Keep the key from also acting on the page (Space pressing a button, Esc, ...).
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        self.recording = None;
        let none = !mods.ctrl && !mods.alt && !mods.shift && !mods.command;
        match key {
            Key::Escape if none => return,
            Key::Backspace | Key::Delete if none => {
                self.keybinds.set(a, None);
            }
            _ => {
                if let Some(other) = self.keybinds.set(a, Some(Binding::from_event(key, mods))) {
                    self.toasts.push((
                        format!(
                            "{} was used for \"{}\"; it's now \"{}\"",
                            Binding::from_event(key, mods).text(),
                            other.label(),
                            a.label()
                        ),
                        Instant::now(),
                    ));
                }
            }
        }
        self.keybinds.save();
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
                "Spotify's player needs a key from your developer account (Premium)."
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
                        .desired_width(200.0)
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

/// `playing` is where something is playing: on this PC, on another device, or nowhere.
pub(crate) fn device_status(s: &EngineState, playing: Option<Here>) -> (&'static str, Color32) {
    match s {
        EngineState::Ready if playing == Some(Here::Pc) => ("Playing on this PC", GOOD),
        EngineState::Ready if playing == Some(Here::Elsewhere) => ("Playing on another device", DIM),
        EngineState::Ready => ("Ready to play", GOOD),
        EngineState::NeedKey => ("Add your Soloist key", DANGER),
        EngineState::Downloading => ("Downloading the player…", ACCENT_HOT),
        EngineState::Starting => ("Starting the player…", ACCENT_HOT),
        EngineState::Unpaired => ("Pick \"Resona\" in Spotify", ACCENT_HOT),
        EngineState::Failed(_) => ("Player stopped", DANGER),
        EngineState::Off => ("Player off", DIMMER),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Here {
    Pc,
    Elsewhere,
}

impl App {
    /// Where something is playing, if it is (see `device_status`).
    pub(crate) fn playing_where(&self) -> Option<Here> {
        let t = self.pb.track.as_ref().filter(|_| self.pb.playing)?;
        Some(if self.pb.elsewhere && !crate::local::is_local(&t.uri) { Here::Elsewhere } else { Here::Pc })
    }

    /// The other device that has the music, playing or paused: what it's called, if known. Only
    /// while there is something to move over to this PC.
    pub(crate) fn other_device(&self) -> Option<String> {
        let t = self.pb.track.as_ref().filter(|_| self.pb.elsewhere)?;
        if crate::local::is_local(&t.uri) || (self.pb.remote.is_none() && !self.pb.playing) {
            return None;
        }
        Some(self.pb.remote.as_ref().map_or_else(|| "Another device".to_owned(), |d| d.name.clone()))
    }
}

/// A device of `kind` (Spotify's word for it) as a small picture centred on `c`, `size` tall.
/// Phones and tablets are drawn: the icon fonts have no glyph for them on every system.
pub(crate) fn paint_device(p: &Painter, c: Pos2, size: f32, kind: &str, col: Color32) {
    match kind {
        "smartphone" | "tablet" => {
            let w = size * if kind == "tablet" { 0.78 } else { 0.56 };
            let r = Rect::from_center_size(c, vec2(w, size * 0.96));
            p.rect_stroke(r, size * 0.14, Stroke::new(size * 0.095, col), egui::StrokeKind::Inside);
            p.circle_filled(pos2(c.x, r.bottom() - size * 0.17), size * 0.06, col);
        }
        "computer" | "tv" | "game_console" | "cast_video" | "stb" => {
            p.text(c, Align2::CENTER_CENTER, ic::PC, icon(size), col);
        }
        _ => {
            p.text(c, Align2::CENTER_CENTER, ic::VOL3, icon(size), col);
        }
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

/// A rounded group of settings rows, with an optional title above it.
pub(crate) fn card(ui: &mut Ui, title: &str, body_fn: impl FnOnce(&mut Ui)) {
    if !title.is_empty() {
        ui.label(egui::RichText::new(title).font(semi(14.0)).color(DIM));
        ui.add_space(8.0);
    }
    Frame::new().fill(PANEL).corner_radius(R_PANEL).inner_margin(Margin::symmetric(20, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body_fn(ui);
    });
    ui.add_space(22.0);
}

/// One setting: a title and description on the left, its control on the right. Rows after the
/// first in a card get a dividing line.
pub(crate) fn setting_row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    if ui.cursor().top() > ui.min_rect().top() + 1.0 {
        let y = ui.cursor().top();
        ui.painter().hline(ui.min_rect().left()..=ui.min_rect().left() + w, y, Stroke::new(1.0, LINE));
    }
    // The text gets what the controls leave (as wide as they were last frame).
    let ctl_id = Id::unique(("setting-controls", title));
    let ctl_w: f32 = ui.data(|d| d.get_temp(ctl_id)).unwrap_or(w * 0.4);
    // In a narrow window (tiling window managers ignore the minimum size) w * 0.62 can be under 160.
    let most = w * 0.62;
    let text_w = (w - ctl_w - 32.0).max(160.0).min(most);
    ui.horizontal(|ui| {
        ui.set_min_height(58.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_w);
            ui.add_space(if desc.is_empty() { 18.0 } else { 10.0 });
            ui.label(egui::RichText::new(title).font(body(14.5)).color(TEXT));
            if !desc.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(desc).font(body(12.5)).color(DIM)).wrap());
            }
            ui.add_space(10.0);
        });
        let right = ui.available_width();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui);
            let used = right - ui.available_width();
            ui.data_mut(|d| d.insert_temp(ctl_id, used));
        });
    });
}

/// A keyboard shortcut drawn as a key cap; `active` while recording.
fn key_chip(ui: &mut Ui, text: &str, active: bool, unset: bool, id: Id) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), semi(13.0), TEXT);
    let size = vec2((g.size().x + 24.0).max(64.0), 32.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let (fill, stroke, fg) = if active {
        (lerp_color(RAISED, ACCENT, 0.25), ACCENT_HOT, TEXT)
    } else if resp.hovered() {
        (HOVER, LINE_STRONG, TEXT)
    } else {
        (RAISED, LINE_STRONG, if unset { DIMMER } else { TEXT })
    };
    ui.painter().rect(r, 7, fill, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, semi(13.0), fg);
    resp
}

/// An on/off switch.
pub(crate) fn toggle(ui: &mut Ui, on: &mut bool, id: &str) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::hover());
    let resp = ui.interact(r, Id::unique(("toggle", id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool(Id::unique(("toggle-anim", id)), *on);
    let fill = lerp_color(if resp.hovered() { ACTIVE } else { HOVER }, ACCENT, t);
    ui.painter().rect_filled(r, 12, fill);
    let x = egui::lerp(r.left() + 12.0..=r.right() - 12.0, t);
    ui.painter().circle_filled(pos2(x, r.center().y), 8.0, ON_ACCENT);
    resp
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
