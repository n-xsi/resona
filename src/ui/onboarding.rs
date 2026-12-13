//! First-run screens: entering a Client ID and signing in.

use crate::ui::*;

impl App {
    /// A centred card on the window background; returns what `add` returns.
    pub(crate) fn card_screen<R>(ui: &mut Ui, size: Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
        egui::CentralPanel::no_frame()
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().rect_filled(full, 0.0, BG);
                let h = size.y.min(full.height() - 32.0);
                let card = Rect::from_center_size(full.center(), vec2(size.x.min(full.width() - 32.0), h));
                ui.painter().rect_filled(card, R_PANEL, PANEL);
                ui.painter().rect_stroke(card, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                let inner = card.shrink2(vec2(36.0, 28.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("card_screen")
                        .auto_shrink([false, true])
                        .show(ui, |ui| add(ui))
                        .inner
                })
                .inner
            })
            .inner
    }

    pub(crate) fn login_screen(&mut self, ui: &mut Ui) {
        let (busy, error, step) = match &self.phase {
            Phase::Login { busy, error, step } => (*busy, error.clone(), step.clone()),
            _ => (true, None, String::new()),
        };
        let mut clicked = false;
        let mut to_setup = false;
        Self::card_screen(ui, vec2(440.0, 420.0), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                logo(ui, r.center(), 30.0);
                ui.add_space(6.0);
                ui.label(egui::RichText::new("resona").font(heavy(40.0)));
                ui.add_space(2.0);
                let sub = "Sign in with Spotify to load your library.";
                ui.label(egui::RichText::new(sub).font(body(14.0)).color(DIM));
                ui.add_space(22.0);
                let label = if busy { "Waiting for your browser…" } else { "Continue with Spotify" };
                if pill(ui, label, vec2(300.0, 48.0), !busy, true).clicked() {
                    clicked = true;
                }
                ui.add_space(14.0);
                let (msg, col) = match &error {
                    Some(e) => (format!("Sign-in failed: {e}"), DANGER),
                    None if busy && !step.is_empty() => (step.clone(), ACCENT),
                    None if busy => ("Finish in the browser tab that opened.".into(), DIM),
                    None => ("Your browser opens once to approve your developer app.".into(), DIMMER),
                };
                ui.label(egui::RichText::new(msg).font(body(13.0)).color(col));
                if !busy {
                    ui.add_space(10.0);
                    if link(ui, "Change Client ID").clicked() {
                        to_setup = true;
                    }
                }
            });
        });
        if clicked {
            self.phase = Phase::Login { busy: true, error: None, step: String::new() };
            self.be.send(Cmd::Login);
        }
        if to_setup {
            self.phase = Phase::Setup { input: self.settings.client_id.clone(), error: None };
        }
    }

    pub(crate) fn setup_screen(&mut self, ui: &mut Ui) {
        let Phase::Setup { input, error } = &mut self.phase else { return };
        let mut submit = None;
        let ctx = ui.ctx().clone();
        Self::card_screen(ui, vec2(600.0, 640.0), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                logo(ui, r.center(), 16.0);
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Connect your Spotify developer app").font(heavy(22.0)));
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Spotify rate-limits the shared app ID that open-source clients use, so browsing stalls. \
                     A free developer app of your own gives Resona its own quota. One-time setup, about a minute.",
                )
                .font(body(13.5))
                .color(DIM),
            );
            ui.add_space(18.0);

            step_head(ui, "1", "Open the developer dashboard and log in with your Spotify account.");
            ui.horizontal(|ui| {
                ui.add_space(34.0);
                if pill(ui, "Open dashboard", vec2(160.0, 34.0), true, false).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(config::DASHBOARD_URL));
                }
            });
            ui.add_space(14.0);

            step_head(ui, "2", "Click Create app. Use any name and description, and add this Redirect URI:");
            ui.horizontal(|ui| {
                ui.add_space(34.0);
                let f = Frame::new().fill(RAISED).corner_radius(6).inner_margin(Margin::symmetric(12, 8));
                f.show(ui, |ui| {
                    ui.label(egui::RichText::new(REDIRECT_URI).font(FontId::monospace(13.5)).color(TEXT));
                });
                if pill(ui, "Copy", vec2(72.0, 34.0), true, false).clicked() {
                    ctx.copy_text(REDIRECT_URI.to_owned());
                }
            });
            ui.add_space(14.0);

            step_head(
                ui,
                "3",
                "Under \"Which API/SDKs are you planning to use?\" tick Web API, accept the terms and save.",
            );
            ui.add_space(14.0);

            step_head(ui, "4", "Open the app's Settings, copy the Client ID and paste it here:");
            ui.add_space(4.0);
            let mut go = false;
            ui.horizontal(|ui| {
                ui.add_space(34.0);
                let w = (ui.available_width() - 124.0).max(200.0);
                let r = plain_field(ui, input, "32-character Client ID", w);
                ui.add_space(6.0);
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    go = true;
                }
                let ok = config::valid_client_id(input.trim());
                if pill(ui, "Continue", vec2(110.0, 36.0), ok, true).clicked() {
                    go = true;
                }
            });
            if go {
                let id = input.trim().to_owned();
                if config::valid_client_id(&id) {
                    submit = Some(id);
                } else {
                    *error = Some("That doesn't look like a Client ID (32 letters and digits).".into());
                }
            }
            if let Some(e) = error.as_ref() {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(34.0);
                    ui.label(egui::RichText::new(e).color(DANGER));
                });
            }
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(
                    "The Client ID isn't a secret; it's stored in your settings and only used to sign in.",
                )
                .font(body(12.0))
                .color(DIMMER),
            );
        });
        if let Some(id) = submit {
            self.be.send(Cmd::SaveClientId(id));
            self.phase = Phase::Login { busy: false, error: None, step: String::new() };
        }
    }
}

/// Rounded button. `primary` uses the accent fill.
pub(crate) fn pill(ui: &mut Ui, label: &str, size: Vec2, enabled: bool, primary: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let hov = enabled && resp.hovered();
    let (fill, fg) = match (enabled, primary) {
        (false, _) => (RAISED, DIMMER),
        (true, true) => (if hov { ACCENT_HOT } else { ACCENT }, ON_ACCENT),
        (true, false) => (if hov { ACTIVE } else { HOVER }, TEXT),
    };
    ui.painter().rect_filled(rect, CornerRadius::same((size.y / 2.0) as u8), fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, semi(if size.y > 40.0 { 15.0 } else { 13.5 }), fg);
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

pub(crate) fn link(ui: &mut Ui, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_owned(), body(13.0), DIM);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let col = if resp.hovered() { TEXT } else { DIM };
    ui.painter().text(rect.left_top(), Align2::LEFT_TOP, label, body(13.0), col);
    if resp.hovered() {
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, col));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub(crate) fn step_head(ui: &mut Ui, n: &str, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 13.0, HOVER);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, semi(13.0), ACCENT);
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(text).font(body(14.0))).wrap());
    });
    ui.add_space(6.0);
}

pub(crate) fn plain_field(ui: &mut Ui, text: &mut String, hint: &str, w: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
    let id = ui.scope_id().with(("field", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, 6, if focused { HOVER } else { RAISED });
    ui.painter().rect_stroke(rect, 6, Stroke::new(1.0, if focused { ACCENT } else { LINE }), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(12.0, 0.0));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(egui::RichText::new(hint).color(DIMMER))
        .frame(Frame::NONE)
        .font(FontId::monospace(13.5))
        .text_color(TEXT)
        .align(Align2::LEFT_CENTER)
        .desired_width(inner.width());
    ui.put(inner, edit)
}
