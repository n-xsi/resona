//! Updates in the interface: the periodic check, the settings rows and the top-bar button.

use crate::config::UpdateMode;
use crate::ui::*;
use crate::update::{self, State};

/// How often a running Resona looks for a new version.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

impl App {
    /// Check for a new version a few seconds after start, then every few hours.
    pub(crate) fn auto_update(&mut self, ctx: &egui::Context) {
        let mode = self.settings.updates;
        if mode == UpdateMode::Off {
            return;
        }
        let now = Instant::now();
        if now >= self.next_update_check {
            self.next_update_check = now + CHECK_EVERY;
            self.updater.check(mode == UpdateMode::Auto);
        }
        ctx.request_repaint_after(self.next_update_check.saturating_duration_since(now));
    }

    /// Start the new version and close this one.
    pub(crate) fn restart_to_update(&mut self, ctx: &egui::Context) {
        match update::restart() {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.toasts.push((format!("Couldn't restart Resona: {e}"), Instant::now())),
        }
    }

    /// A button in the top bar once there's something to do about an update.
    pub(crate) fn update_badge(&mut self, ui: &mut Ui) {
        let (label, w) = match self.updater.state() {
            State::Ready(_) => ("Restart to update", 150.0),
            State::Available(_) => ("Update available", 140.0),
            _ => return,
        };
        let ready = matches!(self.updater.state(), State::Ready(_));
        let resp = pill(ui, label, vec2(w, 34.0), true, true).on_hover_text(if ready {
            "A new version is installed. Restart Resona to use it."
        } else {
            "A new version of Resona is out. Open Settings to install it."
        });
        if resp.clicked() {
            if ready {
                let ctx = ui.ctx().clone();
                self.restart_to_update(&ctx);
            } else {
                self.acts.push(Act::Go(Route::Settings));
            }
        }
    }

    /// The "Updates" rows on the settings page. Changes to the mode go into `s`.
    pub(crate) fn update_settings(&mut self, ui: &mut Ui, s: &mut config::Settings) {
        let state = self.updater.state();
        let desc = match &state {
            State::Disabled(why) => (*why).to_owned(),
            State::Idle => {
                "Resona looks for new versions on its GitHub releases and asks before installing one.".into()
            }
            State::Checking => "Checking for updates…".into(),
            State::UpToDate => "You have the latest version.".into(),
            State::Available(r) => format!("Version {} is available.", r.version),
            State::Downloading { version, done, total } => {
                let pct = if *total > 0 { (*done as f64 / *total as f64 * 100.0).round() as u32 } else { 0 };
                format!("Downloading {version}… {pct}%")
            }
            State::Ready(v) => format!("Version {v} is installed. Restart Resona to start using it."),
            State::Failed(e) => e.clone(),
        };
        setting_row(ui, &format!("Resona {}", update::VERSION), &desc, |ui| match &state {
            State::Disabled(_) => {}
            State::Ready(_) => {
                if pill(ui, "Restart now", vec2(116.0, 34.0), true, true).clicked() {
                    let ctx = ui.ctx().clone();
                    self.restart_to_update(&ctx);
                }
            }
            State::Available(r) => {
                if pill(ui, &format!("Install {}", r.version), vec2(116.0, 34.0), true, true).clicked() {
                    self.updater.install();
                }
                if pill(ui, "What's new", vec2(104.0, 34.0), true, false).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&r.url));
                }
            }
            _ => {
                if pill(ui, "Check now", vec2(104.0, 34.0), !state.busy(), false).clicked() {
                    self.updater.check(false);
                    self.next_update_check = Instant::now() + CHECK_EVERY;
                }
            }
        });
        if !matches!(state, State::Disabled(_)) {
            setting_row(ui, "Automatic updates", "Updates are checked every few hours and when Resona starts.", |ui| {
                egui::ComboBox::from_id_salt("update-mode").width(170.0).selected_text(s.updates.label()).show_ui(
                    ui,
                    |ui| {
                        for m in UpdateMode::ALL {
                            ui.selectable_value(&mut s.updates, m, m.label());
                        }
                    },
                );
            });
        }
    }
}
