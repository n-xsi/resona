//! Search results page.

use crate::ui::*;

impl App {
    pub(crate) fn page_search(&mut self, ui: &mut Ui) {
        // Debounced query
        if let Some(t) = self.search_edit {
            let q = self.search_q.trim().to_owned();
            if t.elapsed() > Duration::from_millis(350) {
                self.search_edit = None;
                if !q.is_empty() && q != self.search_sent {
                    self.search_sent = q.clone();
                    self.be.send(Cmd::Search(q));
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(120));
            }
        }
        if self.search_q.trim().is_empty() {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(ic::SEARCH).font(icon(40.0)).color(DIMMER));
                ui.add_space(14.0);
                ui.label(egui::RichText::new("Search Spotify").font(heavy(26.0)));
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Songs, artists, albums and playlists. Ctrl+K jumps to the search box.")
                        .color(DIM),
                );
            });
            return;
        }
        let Some(res) = self.search.take() else {
            ui.add_space(20.0);
            ui.label(egui::RichText::new("Searching…").color(DIMMER));
            return;
        };
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("Results for \"{}\"", res.query)).font(heavy(26.0)));
        ui.add_space(14.0);
        if res.tracks.is_empty() && res.artists.is_empty() && res.albums.is_empty() && res.playlists.is_empty() {
            ui.label(egui::RichText::new("Nothing found. Check the spelling or try fewer words.").color(DIM));
        }
        if !res.tracks.is_empty() {
            let n = res.tracks.len().min(6);
            self.panel(ui, "Songs", |s, ui| {
                s.track_list(
                    ui,
                    "search",
                    &res.tracks[..n],
                    ListOpts { album: true, art: true, header: false, numbers: true, edit: false },
                );
            });
        }
        if !res.artists.is_empty() {
            self.panel(ui, "Artists", |s, ui| s.artist_cards(ui, &res.artists));
        }
        if !res.albums.is_empty() {
            self.panel(ui, "Albums", |s, ui| s.album_cards(ui, &res.albums));
        }
        if !res.playlists.is_empty() {
            self.panel(ui, "Playlists", |s, ui| s.playlist_cards(ui, &res.playlists));
        }
        self.search = Some(res);
    }
}
