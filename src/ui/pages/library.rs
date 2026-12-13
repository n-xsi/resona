//! Library page: everything saved, as a filterable grid.

use crate::ui::*;

impl App {
    /// Everything saved, as a grid of covers.
    pub(crate) fn page_library(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        overline(ui, ui.cursor().min, "YOUR MUSIC");
        ui.add_space(24.0);
        ui.label(egui::RichText::new("Library").font(heavy(40.0)).color(TEXT));
        let all = self.lib_items();
        let count = |k: LibKind| all.iter().filter(|i| i.kind == k && i.key != "liked").count();
        let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
        let meta = format!(
            "{}  ·  {}  ·  {}",
            plural(count(LibKind::Playlist), "playlist"),
            plural(count(LibKind::Album), "album"),
            plural(count(LibKind::Artist), "artist")
        );
        ui.label(egui::RichText::new(meta).font(semi(14.0)).color(DIM));
        ui.add_space(18.0);

        // Kinds on the left, filter and sort on the right.
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let mut x = bar.left();
        for (k, label) in [
            (None, "All"),
            (Some(LibKind::Playlist), "Playlists"),
            (Some(LibKind::Album), "Albums"),
            (Some(LibKind::Artist), "Artists"),
        ] {
            let on = self.lib_page_kind == k;
            let g = ui.painter().layout_no_wrap(label.into(), semi(13.0), TEXT);
            let r = Rect::from_min_size(pos2(x, bar.top() + 1.0), vec2(g.size().x + 28.0, 32.0));
            let resp = ui
                .interact(r, Id::unique(("lib-chip", label)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                r,
                16,
                if on {
                    ACCENT
                } else if resp.hovered() {
                    HOVER
                } else {
                    RAISED
                },
            );
            ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
            if resp.clicked() {
                self.lib_page_kind = k;
            }
            x = r.right() + 8.0;
        }
        let sort_r = Rect::from_min_size(pos2(bar.right() - 150.0, bar.top() + 1.0), vec2(150.0, 32.0));
        let sresp =
            ui.interact(sort_r, Id::unique("lib-sort"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(sort_r, R_CARD, if sresp.hovered() { HOVER } else { RAISED });
        ui.painter().text(
            pos2(sort_r.left() + 16.0, sort_r.center().y),
            Align2::CENTER_CENTER,
            ic::SORT,
            icon(12.0),
            DIM,
        );
        ui.painter().text(
            pos2(sort_r.left() + 32.0, sort_r.center().y),
            Align2::LEFT_CENTER,
            self.side.sort.label(),
            semi(13.0),
            TEXT,
        );
        ui.painter().text(
            pos2(sort_r.right() - 16.0, sort_r.center().y),
            Align2::CENTER_CENTER,
            ic::DOWN,
            icon(10.0),
            DIM,
        );
        egui::Popup::menu(&sresp).show(|ui| {
            for s in [LibSort::Recent, LibSort::Alpha, LibSort::Creator] {
                if menu_item(ui, if self.side.sort == s { ic::CHECK } else { "" }, s.label()).clicked() {
                    self.side.sort = s;
                    self.side.save();
                    ui.close();
                }
            }
        });
        let fw = (sort_r.left() - 10.0 - (x + 16.0)).min(260.0);
        if fw > 120.0 {
            let fr = Rect::from_min_size(pos2(sort_r.left() - 10.0 - fw, bar.top() + 1.0), vec2(fw, 32.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(fr), |ui| {
                search_field(ui, &mut self.lib_page_q, "Filter", fw, 32.0, false);
            });
        }
        ui.add_space(22.0);

        let items = self.sorted_items(self.lib_page_kind, &self.lib_page_q.clone());
        if items.is_empty() {
            ui.label(
                egui::RichText::new(if self.library_loaded { "Nothing matches." } else { "Loading…" }).color(DIMMER),
            );
            return;
        }
        let w = ui.available_width();
        let gap = 18.0;
        let cols = ((w + gap) / (180.0 + gap)).floor().max(2.0);
        let cw = (w - gap * (cols - 1.0)) / cols;
        let ch = cw + 62.0;
        let origin = ui.cursor().min;
        let rows = (items.len() as f32 / cols).ceil();
        let (area, _) = ui.allocate_exact_size(vec2(w, rows * (ch + gap)), Sense::hover());
        for (i, it) in items.iter().enumerate() {
            let (c, r) = ((i as f32 % cols), (i as f32 / cols).floor());
            let card = Rect::from_min_size(origin + vec2(c * (cw + gap), r * (ch + gap)), vec2(cw, ch));
            if !ui.is_rect_visible(card) {
                continue;
            }
            let resp = ui
                .interact(card, Id::unique(("lib-card", &it.key)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let hov = hover_ok(ui) && resp.hovered();
            if hov {
                ui.painter().rect_filled(card.expand(8.0), R_CARD, PANEL);
            }
            let art_r = Rect::from_min_size(card.min, vec2(cw, cw));
            if it.key == "liked" {
                liked_art(ui.painter(), art_r, R_ART);
            } else {
                let round = if it.kind == LibKind::Artist { (cw / 2.0) as u8 } else { R_ART };
                art(ui, art_r, it.image.as_deref(), round, it.glyph());
            }
            let on = self.is_ctx(&it.key);
            let tcol = if on { ACCENT_HOT } else { TEXT };
            let g = line_galley(ui, &it.title, semi(14.5), tcol, cw);
            ui.painter().galley(pos2(card.left(), art_r.bottom() + 12.0), g, tcol);
            let g = line_galley(ui, &it.sub, body(12.5), DIM, cw);
            ui.painter().galley(pos2(card.left(), art_r.bottom() + 34.0), g, DIM);
            // Play button on hover (or while this one plays).
            if hov || on {
                let pc = art_r.right_bottom() - vec2(30.0, 30.0);
                let pr = Rect::from_center_size(pc, vec2(44.0, 44.0));
                let presp = ui
                    .interact(pr, Id::unique(("lib-card-play", &it.key)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().circle_filled(pc + vec2(0.0, 3.0), 22.0, Color32::from_black_alpha(90));
                ui.painter().circle_filled(pc, 22.0, if presp.hovered() { ACCENT_HOT } else { ACCENT });
                play_glyph(ui.painter(), pc, 11.0, on && self.pb.playing, ON_ACCENT);
                if presp.clicked() {
                    self.acts.push(if on { Act::Cmd(Cmd::TogglePause) } else { Act::PlayKey(it.key.clone()) });
                }
            }
            let pinned = self.side.pins.contains(&it.key);
            self.lib_item_clicks(ui, &resp, it, pinned);
        }
        let _ = area;
    }
}
