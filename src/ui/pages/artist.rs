//! Artist page.

use crate::ui::*;

impl App {
    pub(crate) fn page_artist(&mut self, ui: &mut Ui, id: &str) {
        let key = format!("artist:{id}");
        let Some(a) = self.artists.remove(&key) else {
            ui.add_space(40.0);
            ui.label(egui::RichText::new("Loading…").color(DIMMER));
            return;
        };
        let w = ui.available_width();
        let h = 320.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let img = Rect::from_min_size(pos2(rect.right() - h - 10.0, rect.top()), vec2(h, h));
        hero_art(ui, img, model::pick_image(&a.artist.images, 640).as_deref(), BG);
        let tw = (img.left() + h * 0.3 - rect.left()).min(w - 40.0);
        let mut y = rect.top() + 50.0;
        overline(ui, pos2(rect.left(), y), "ARTIST");
        y += 26.0;
        y += hero_title(ui, pos2(rect.left(), y), &a.artist.name, tw, 68.0);
        let mut sub = a.artist.genres.iter().take(3).map(|g| capitalize(g)).collect::<Vec<_>>().join("  ·  ");
        if a.artist.followers.total > 0 {
            if !sub.is_empty() {
                sub.push_str("  ·  ");
            }
            sub.push_str(&format!("{} followers", group_digits(a.artist.followers.total as u64)));
        }
        if !sub.is_empty() {
            let g = line_galley(ui, &sub, body(14.5), DIM, tw);
            let gh = g.size().y;
            ui.painter().galley(pos2(rect.left(), y), g, DIM);
            y += gh;
        }
        y += 26.0;
        self.hero_buttons(ui, pos2(rect.left(), y), &key, &a.top, "Listen");

        if !a.top.is_empty() {
            self.panel(ui, "Popular", |s, ui| {
                s.track_list(ui, &key, &a.top, ListOpts { album: true, art: true, header: false, numbers: true });
            });
        }
        if !a.albums.is_empty() {
            self.panel(ui, "Albums", |s, ui| s.album_cards(ui, &a.albums));
        }
        self.artists.insert(key, a);
    }
}
