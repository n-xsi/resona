//! Window chrome: the custom title bar, resize edges, the top bar with back/forward and search, and
//! the profile chip.

use crate::ui::*;

impl App {
    /// One bar across the top: brand over the sidebar, then navigation and search, the
    /// account, and the window buttons. The empty parts drag the window.
    pub(crate) fn header(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(rect, 0.0, BG);
        let side_w = self.side_w();
        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(side_w, rect.height())), 0.0, SIDEBAR);
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(rect, Id::unique("titlebar-drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        let cy = rect.center().y;
        if self.folded() {
            logo(ui, pos2(rect.left() + side_w / 2.0, cy), 10.0);
        } else {
            logo(ui, pos2(rect.left() + 36.0, cy), 10.0);
            ui.painter().text(pos2(rect.left() + 56.0, cy), Align2::LEFT_CENTER, "Resona", heavy(19.0), TEXT);
        }

        let controls_w = 3.0 * 42.0 + 14.0;
        let bar = Rect::from_min_max(
            pos2(rect.left() + side_w + 28.0, cy - 20.0),
            pos2(rect.right() - controls_w - 10.0, cy + 20.0),
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| self.top_bar(ui),
        );

        window_buttons(ui, rect.right() - 14.0, cy, HOVER);
    }

    pub(crate) fn top_bar(&mut self, ui: &mut Ui) {
        let h = 40.0;
        if nav_btn(ui, ic::BACK, !self.back.is_empty(), "Go back").clicked() {
            self.acts.push(Act::Back);
        }
        if nav_btn(ui, ic::FORWARD, !self.fwd.is_empty(), "Go forward").clicked() {
            self.acts.push(Act::Forward);
        }
        ui.add_space(10.0);
        let bar = self.fit == Fit::Bar;
        // What's beside it: settings and the account, which is only its picture in narrow windows.
        let beside = if bar { 40.0 + 8.0 + 40.0 + 24.0 } else { 230.0 };
        let w = (ui.available_width() - beside).clamp(if bar { 90.0 } else { 180.0 }, 380.0);
        let focus = std::mem::take(&mut self.search_focus);
        let r = search_field(ui, &mut self.search_q, "Search songs, artists, albums", w, h, focus);
        if r.changed() {
            self.search_edit = Some(Instant::now());
            if self.route != Route::Search {
                self.acts.push(Act::Go(Route::Search));
            }
        }
        if r.gained_focus() && !self.search_q.trim().is_empty() && self.route != Route::Search {
            self.acts.push(Act::Go(Route::Search));
        }
        // Settings and the account sit over the player column: settings lines up with the
        // player card's left edge and the account fills the rest up to the window buttons.
        let gap = 8.0;
        let col_left = ui.ctx().content_rect().right() - PLAYER_W;
        let chip_w = if bar { h } else { (ui.max_rect().right() - col_left - h - gap).max(120.0) };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            self.profile_chip(ui, chip_w);
            ui.add_space(gap);
            if square_btn(ui, ic::SETTINGS, h, self.route == Route::Settings, "Settings").clicked() {
                self.acts.push(Act::Go(Route::Settings));
            }
            ui.add_space(12.0);
            self.update_badge(ui);
        });
    }

    /// The account button, `w` wide; the name is shortened to fit.
    pub(crate) fn profile_chip(&mut self, ui: &mut Ui, w: f32) {
        let me = self.me.clone().unwrap_or_default();
        let name = if me.display_name.is_empty() { "Account".to_string() } else { me.display_name.clone() };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        p.rect_filled(rect, R_CARD, if resp.hovered() || self.profile_open { HOVER } else { RAISED });
        let av = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(28.0, 28.0));
        let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        p.rect_filled(av, 6, ACCENT);
        p.text(av.center(), Align2::CENTER_CENTER, initial, semi(13.0), ON_ACCENT);
        if let Some(u) = model::pick_image(&me.images, 64) {
            art_image(ui, av, &u, 6);
        }
        if w > 80.0 {
            let g = line_galley(ui, &name, semi(13.0), TEXT, rect.right() - 30.0 - av.right() - 10.0);
            ui.painter().galley(pos2(av.right() + 10.0, rect.center().y - g.size().y / 2.0), g, TEXT);
            ui.painter().text(
                pos2(rect.right() - 15.0, rect.center().y + 1.0),
                Align2::CENTER_CENTER,
                ic::DOWN,
                icon(9.0),
                DIM,
            );
        }
        if resp.clicked() {
            self.profile_open = !self.profile_open;
        }
        if self.profile_open {
            let area = egui::Area::new(Id::unique("profile_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos2(rect.right() - 220.0, rect.bottom() + 8.0))
                .show(ui.ctx(), |ui| {
                    Frame::new()
                        .fill(RAISED)
                        .stroke(Stroke::new(1.0, LINE_STRONG))
                        .corner_radius(R_CARD)
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(208.0);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&me.display_name).font(semi(14.0)));
                                    if !me.product.is_empty() {
                                        let plan = format!("Spotify {}", capitalize(&me.product));
                                        ui.label(egui::RichText::new(plan).font(body(12.0)).color(DIM));
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            if menu_item(ui, ic::SETTINGS, "Settings").clicked() {
                                self.profile_open = false;
                                self.acts.push(Act::Go(Route::Settings));
                            }
                            if menu_item(ui, ic::SIGN_OUT, "Log out").clicked() {
                                self.profile_open = false;
                                self.be.send(Cmd::Logout);
                            }
                        });
                });
            let clicked_out = ui.ctx().input(|i| i.pointer.any_pressed())
                && !area.response.contains_pointer()
                && !resp.contains_pointer();
            if clicked_out {
                self.profile_open = false;
            }
        }
    }
}

pub(crate) const TITLE_H: f32 = 34.0;

pub(crate) const HEADER_H: f32 = 68.0;

/// Our own title strip (the window has no system frame): drag to move, double-click to
/// maximize, and minimize / maximize / close buttons on the right.
pub(crate) fn title_bar(ui: &mut Ui, sidebar_w: f32) {
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, BG);
    if sidebar_w > 0.0 {
        p.rect_filled(Rect::from_min_size(rect.min, vec2(sidebar_w, rect.height())), 0.0, SIDEBAR);
    }
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    // Drag area first, so the buttons drawn after it take the clicks.
    let drag = ui.interact(rect, Id::unique("titlebar-drag"), Sense::click_and_drag());
    if drag.double_clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    let bw = 46.0;
    let buttons = [
        (ic::WIN_MIN, "Minimize", 0u8),
        (if maximized { ic::WIN_RESTORE } else { ic::WIN_MAX }, if maximized { "Restore" } else { "Maximize" }, 1),
        (ic::WIN_CLOSE, "Close", 2),
    ];
    for (i, (glyph, tip, kind)) in buttons.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.right() - bw * (3 - i) as f32, rect.top()), vec2(bw, rect.height()));
        let resp = ui.interact(r, Id::unique(("winbtn", i)), Sense::click()).on_hover_text(*tip);
        let close = *kind == 2;
        if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, if close { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { HOVER });
        }
        let col = if resp.hovered() { if close { Color32::WHITE } else { TEXT } } else { DIM };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *glyph, icon(10.0), col);
        if resp.clicked() {
            ctx.send_viewport_cmd(match kind {
                0 => egui::ViewportCommand::Minimized(true),
                1 => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Close,
            });
        }
    }
}

/// Resize from the window edges and corners (lost along with the system frame).
pub(crate) fn resize_edges(ctx: &egui::Context) {
    use egui::{ResizeDirection as D, ViewportCommand};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let r = ctx.content_rect();
    let m = 6.0;
    let (l, rt, t, b) = (pos.x - r.left() < m, r.right() - pos.x < m, pos.y - r.top() < m, r.bottom() - pos.y < m);
    let dir = match (l, rt, t, b) {
        (true, _, true, _) => Some(D::NorthWest),
        (_, true, true, _) => Some(D::NorthEast),
        (true, _, _, true) => Some(D::SouthWest),
        (_, true, _, true) => Some(D::SouthEast),
        (true, ..) => Some(D::West),
        (_, true, ..) => Some(D::East),
        (_, _, true, _) => Some(D::North),
        (_, _, _, true) => Some(D::South),
        _ => None,
    };
    let Some(dir) = dir else { return };
    ctx.set_cursor_icon(match dir {
        D::North | D::South => CursorIcon::ResizeVertical,
        D::East | D::West => CursorIcon::ResizeHorizontal,
        D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

pub(crate) fn nav_btn(ui: &mut Ui, glyph: &str, enabled: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 40.0), Sense::click());
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip) } else { resp };
    let col = if !enabled {
        DIMMER
    } else if resp.hovered() {
        TEXT
    } else {
        DIM
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon(13.0), col);
    resp
}

/// Minimize / maximize / close, ending at `right`, centred on `cy`.
pub(crate) fn window_buttons(ui: &mut Ui, right: f32, cy: f32, hover: Color32) {
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let buttons = [
        (ic::WIN_MIN, "Minimize", 0u8),
        (if maximized { ic::WIN_RESTORE } else { ic::WIN_MAX }, if maximized { "Restore" } else { "Maximize" }, 1),
        (ic::WIN_CLOSE, "Close", 2),
    ];
    for (i, (glyph, tip, kind)) in buttons.iter().enumerate() {
        let x = right - 42.0 * (3 - i) as f32;
        let r = Rect::from_min_size(pos2(x, cy - 20.0), vec2(40.0, 40.0));
        let resp = ui.interact(r, Id::unique(("winbtn", i)), Sense::click()).on_hover_text(*tip);
        let close = *kind == 2;
        if resp.hovered() {
            ui.painter().rect_filled(r, R_CARD, if close { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { hover });
        }
        let col = if resp.hovered() { if close { Color32::WHITE } else { TEXT } } else { DIM };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *glyph, icon(10.0), col);
        if resp.clicked() {
            ctx.send_viewport_cmd(match kind {
                0 => egui::ViewportCommand::Minimized(true),
                1 => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Close,
            });
        }
    }
}

pub(crate) fn logo(ui: &Ui, c: Pos2, r: f32) {
    egui::Image::new(egui::include_image!("../../assets/logo128.png"))
        .paint_at(ui, Rect::from_center_size(c, vec2(r * 2.4, r * 2.4)));
}
