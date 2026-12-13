//! Playlist, album and Liked Songs pages.

use crate::ui::*;

impl App {
    pub(crate) fn page_collection(&mut self, ui: &mut Ui, key: &str) {
        let Some(c) = self.colls.remove(key) else {
            ui.add_space(40.0);
            ui.label(egui::RichText::new("Loading…").color(DIMMER));
            return;
        };
        let w = ui.available_width();
        let h = 290.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let img = Rect::from_min_size(pos2(rect.right() - h - 10.0, rect.top()), vec2(h, h));
        if c.kind == Some(Kind::Liked) {
            ui.painter().text(
                img.center(),
                Align2::CENTER_CENTER,
                ic::HEART_FILL,
                icon(h * 0.5),
                ACCENT.gamma_multiply(0.45),
            );
        } else {
            hero_art(ui, img, c.image.as_deref(), BG);
        }
        let tw = (img.left() + h * 0.3 - rect.left()).min(w - 40.0);
        let label = match c.kind {
            Some(Kind::Album) => "ALBUM",
            Some(Kind::Liked) => "YOUR LIBRARY",
            _ => "PLAYLIST",
        };
        let mut y = rect.top() + 34.0;
        overline(ui, pos2(rect.left(), y), label);
        y += 26.0;
        y += hero_title(ui, pos2(rect.left(), y), &c.title, tw, 60.0);
        if !c.description.is_empty() {
            let g = wrap_galley(ui, &c.description, body(14.0), DIM, tw * 0.9, 2);
            let gh = g.size().y;
            ui.painter().galley(pos2(rect.left(), y), g, DIM);
            y += gh + 8.0;
        }
        let dur: u64 = c.tracks.iter().map(|t| t.duration_ms).sum();
        let count = (c.total as usize).max(c.tracks.len());
        let lead = match c.kind {
            Some(Kind::Album) => c.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(", "),
            Some(Kind::Liked) => self.me.as_ref().map(|m| m.display_name.clone()).unwrap_or_default(),
            _ => c.owner.clone(),
        };
        let mut meta = lead.clone();
        if !c.year.is_empty() {
            meta.push_str(&format!("  ·  {}", c.year));
        }
        meta.push_str(&format!("  ·  {} song{}", count, if count == 1 { "" } else { "s" }));
        if c.complete && dur > 0 {
            meta.push_str(&format!(", {}", model::fmt_total(dur)));
        }
        let g = line_galley(ui, &meta, semi(14.0), TEXT, tw);
        let meta_rect = Rect::from_min_size(pos2(rect.left(), y), g.size());
        ui.painter().galley(meta_rect.min, g, TEXT);
        if c.kind == Some(Kind::Album) {
            if let Some(first) = c.artists.first().filter(|a| !a.id.is_empty()) {
                let lr = Rect::from_min_size(
                    meta_rect.min,
                    vec2(text_width(ui, &lead, semi(14.0)).min(tw), meta_rect.height()),
                );
                let r = ui
                    .interact(lr, Id::unique(("hdrartist", key)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if r.hovered() {
                    ui.painter().hline(lr.x_range(), lr.bottom(), Stroke::new(1.0, TEXT));
                }
                if r.clicked() {
                    self.acts.push(Act::Go(Route::Artist(first.id.clone())));
                }
            }
        }
        y += meta_rect.height() + 24.0;
        self.hero_buttons(ui, pos2(rect.left(), y), key, &c.tracks, "Play");

        if c.tracks.is_empty() && c.complete {
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Nothing here yet.").color(DIM));
        } else {
            let opts = ListOpts {
                album: c.kind != Some(Kind::Album),
                art: c.kind != Some(Kind::Album),
                header: true,
                numbers: true,
            };
            Frame::new()
                .fill(PANEL)
                .corner_radius(R_PANEL)
                .inner_margin(Margin { left: 10, right: 10, top: 8, bottom: 10 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.track_list(ui, key, &c.tracks, opts);
                    if !c.complete {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(format!("Loading {} of {}…", c.tracks.len(), count)).color(DIMMER),
                            );
                        });
                    }
                });
        }
        self.colls.insert(key.to_owned(), c);
    }
}
