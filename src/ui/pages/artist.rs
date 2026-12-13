//! Artist page: a header with the artist's photo and numbers, then tabs for an overview, every
//! song they're on, and their full discography.

use crate::ui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ArtistTab {
    #[default]
    Overview,
    Songs,
    Discography,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SongSort {
    #[default]
    Newest,
    Oldest,
    Title,
}

impl SongSort {
    const ALL: [SongSort; 3] = [SongSort::Newest, SongSort::Oldest, SongSort::Title];

    fn label(self) -> &'static str {
        match self {
            SongSort::Newest => "Newest first",
            SongSort::Oldest => "Oldest first",
            SongSort::Title => "Title",
        }
    }
}

/// What the artist page is showing; reset when another artist is opened.
#[derive(Default)]
pub(crate) struct ArtistView {
    id: String,
    tab: ArtistTab,
    /// Discography filter: an album group, or all of them.
    group: Option<&'static str>,
    filter: String,
    sort: SongSort,
    /// Show 10 popular songs instead of 5.
    more: bool,
}

/// Release groups as Spotify names them, with their headings.
const GROUPS: [(&str, &str); 4] =
    [("album", "Albums"), ("single", "Singles & EPs"), ("compilation", "Compilations"), ("appears_on", "Appears on")];

impl ArtistView {
    /// For previews: open `id` on a tab (songs, discography).
    pub(crate) fn preview(id: &str, tab: &str) -> Self {
        let tab = match tab {
            "songs" => ArtistTab::Songs,
            "discography" => ArtistTab::Discography,
            _ => ArtistTab::Overview,
        };
        ArtistView { id: id.to_owned(), tab, ..Default::default() }
    }
}

impl App {
    pub(crate) fn page_artist(&mut self, ui: &mut Ui, id: &str) {
        let key = format!("artist:{id}");
        let Some(a) = self.artists.remove(&key) else {
            ui.add_space(40.0);
            ui.label(egui::RichText::new("Loading…").color(DIMMER));
            return;
        };
        if self.artist_view.id != id {
            self.artist_view = ArtistView { id: id.to_owned(), ..Default::default() };
        }
        self.artist_header(ui, &a, &key);
        ui.add_space(24.0);

        let tabs = [
            (ArtistTab::Overview, "Overview"),
            (ArtistTab::Songs, "All songs"),
            (ArtistTab::Discography, "Discography"),
        ];
        let cur = tabs.iter().position(|(t, _)| *t == self.artist_view.tab).unwrap_or(0);
        let labels: Vec<&str> = tabs.iter().map(|(_, l)| *l).collect();
        if let Some(i) = chip_row(ui, &labels, cur, "artist-tab") {
            self.artist_view.tab = tabs[i].0;
            self.artist_view.group = None;
        }
        ui.add_space(26.0);

        match self.artist_view.tab {
            ArtistTab::Overview => self.artist_overview(ui, &a, &key),
            ArtistTab::Songs => self.artist_all_songs(ui, &a),
            ArtistTab::Discography => self.artist_discography(ui, &a),
        }
        ui.add_space(24.0);
        self.artists.insert(key, a);
    }

    /// The artist's own releases (not ones they only appear on).
    fn own_releases(a: &ArtistPage) -> impl Iterator<Item = &Album> {
        a.albums.iter().filter(|al| al.album_group != "appears_on")
    }

    /// A panel tinted with the photo's main colour: round portrait, name, numbers, buttons.
    fn artist_header(&mut self, ui: &mut Ui, a: &ArtistPage, key: &str) {
        let w = ui.available_width();
        let h = if w >= 700.0 { 300.0 } else { 250.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let img = model::pick_image(&a.artist.images, 640);
        let tint = img.as_deref().and_then(|u| art_tint(ui, u));
        let fill = tint.map(|c| lerp_color(PANEL, c, 0.30)).unwrap_or(PANEL);
        ui.painter().rect_filled(rect, R_PANEL, fill);

        let d = (h - 76.0).min(w * 0.3);
        let pr = Rect::from_min_size(pos2(rect.left() + 38.0, rect.center().y - d / 2.0), vec2(d, d));
        // A soft ring of the tint around the portrait.
        let ring = tint.map(|c| lerp_color(fill, c, 0.55)).unwrap_or(LINE_STRONG);
        ui.painter().circle_filled(pr.center(), d / 2.0 + 6.0, ring);
        art(ui, pr, img.as_deref(), (d / 2.0) as u8, ic::PERSON);

        let left = pr.right() + 36.0;
        let tw = rect.right() - 36.0 - left;
        let fs = fit_title(ui, &a.artist.name, tw, 76.0);
        let title_h = line_galley(ui, &a.artist.name, heavy(fs), TEXT, tw).size().y + 4.0;
        // One line when it fits, otherwise one fact per line (never cut off mid-phrase).
        let parts = self.artist_stats(a);
        let one = parts.join("   ·   ");
        let fits = ui.painter().layout_no_wrap(one.clone(), body(14.0), DIM).size().x <= tw;
        let stats = ui.painter().layout(if fits { one } else { parts.join("\n") }, body(14.0), DIM, tw);
        let stats_h = stats.size().y;
        let block = 26.0 + title_h + 8.0 + stats_h + 26.0 + 44.0;
        let mut y = rect.top() + ((h - block) / 2.0).max(16.0);
        overline(ui, pos2(left, y), "ARTIST");
        y += 26.0;
        y += hero_title(ui, pos2(left, y), &a.artist.name, tw, 76.0);
        y += 8.0;
        ui.painter().galley(pos2(left, y), stats, DIM);
        y += stats_h + 26.0;

        self.hero_buttons(ui, pos2(left, y), key, &a.top, "Play");
        // Third button: every song.
        let r = Rect::from_min_size(pos2(left + 124.0 + 34.0 * 2.0 + 18.0, y), vec2(116.0, 44.0));
        // (The All songs tab is right below when there's no room for it here.)
        if r.right() <= rect.right() - 24.0 && ghost_pill(ui, r, "All songs", Id::unique(("artist-all", key))).clicked()
        {
            self.artist_view.tab = ArtistTab::Songs;
        }
    }

    /// "Hip hop · Rap  ·  8 albums · 31 singles  ·  2014–2026  ·  12 liked songs"
    fn artist_stats(&self, a: &ArtistPage) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        let genres: Vec<String> = a.artist.genres.iter().take(2).map(|g| capitalize(g)).collect();
        if !genres.is_empty() {
            parts.push(genres.join(" · "));
        }
        let count = |g: &str| a.albums.iter().filter(|al| al.album_group == g).count();
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let (albums, singles) = (count("album"), count("single"));
        let mut rel = Vec::new();
        if albums > 0 {
            rel.push(plural(albums, "album", "albums"));
        }
        if singles > 0 {
            rel.push(plural(singles, "single", "singles"));
        }
        if !rel.is_empty() {
            parts.push(rel.join(" · "));
        }
        let years: Vec<&str> = Self::own_releases(a).map(|al| al.year()).filter(|y| !y.is_empty()).collect();
        if let (Some(first), Some(last)) = (years.iter().min(), years.iter().max()) {
            parts.push(if first == last { first.to_string() } else { format!("{first}–{last}") });
        }
        let liked = self.liked_by(&a.artist.id).len();
        if liked > 0 {
            parts.push(plural(liked, "liked song", "liked songs"));
        }
        parts
    }

    /// Songs in Liked Songs by this artist, if Liked Songs has been loaded.
    fn liked_by(&self, artist_id: &str) -> Vec<Track> {
        self.colls
            .get("liked")
            .map(|c| c.tracks.iter().filter(|t| t.artists.iter().any(|x| x.id == artist_id)).cloned().collect())
            .unwrap_or_default()
    }

    fn artist_overview(&mut self, ui: &mut Ui, a: &ArtistPage, key: &str) {
        let w = ui.available_width();
        let latest = Self::own_releases(a).max_by(|x, y| x.release_date.cmp(&y.release_date)).cloned();
        let n = if self.artist_view.more { 10 } else { 5 };
        let top: Vec<Track> = a.top.iter().take(n).cloned().collect();

        let popular = |s: &mut Self, ui: &mut Ui| {
            section_head(ui, "Popular", None);
            if top.is_empty() {
                ui.label(egui::RichText::new("No songs found.").font(body(13.0)).color(DIMMER));
                return;
            }
            s.track_list(ui, key, &top, ListOpts { album: false, art: true, header: false, numbers: true });
            if a.top.len() > 5 {
                ui.add_space(6.0);
                let label = if s.artist_view.more { "Show less" } else { "Show more" };
                if link(ui, label).clicked() {
                    s.artist_view.more = !s.artist_view.more;
                }
            }
        };
        match &latest {
            Some(al) if w >= 900.0 => {
                let gap = 32.0;
                let rw = (w * 0.3).clamp(240.0, 320.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(w - rw - gap, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(w - rw - gap);
                            popular(self, ui);
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(vec2(rw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(rw);
                        section_head(ui, "Latest release", None);
                        self.latest_release(ui, al, rw);
                    });
                });
            }
            _ => {
                popular(self, ui);
                if let Some(al) = &latest {
                    ui.add_space(28.0);
                    section_head(ui, "Latest release", None);
                    self.latest_release(ui, al, 260.0);
                }
            }
        }
        ui.add_space(32.0);

        let liked = self.liked_by(&a.artist.id);
        if !liked.is_empty() {
            section_head(ui, "In your Liked Songs", None);
            self.track_cards(ui, &format!("artist-liked:{}", a.artist.id), &liked);
            ui.add_space(24.0);
        }
        let (fit, _, _) = Self::shelf_layout(ui);
        for (g, title) in GROUPS {
            let items: Vec<Album> = a.albums.iter().filter(|al| al.album_group == g).cloned().collect();
            if items.is_empty() {
                continue;
            }
            let more = (items.len() > fit).then_some("Show all");
            if section_head(ui, title, more) {
                self.artist_view.tab = ArtistTab::Discography;
                self.artist_view.group = Some(g);
            }
            self.shelf(ui, &items, |s, ui, rect, _i, al| s.release_card(ui, rect, al));
            ui.add_space(24.0);
        }
    }

    /// The newest release as one large card.
    fn latest_release(&mut self, ui: &mut Ui, al: &Album, w: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(w, w + 56.0), Sense::hover());
        self.release_card(ui, rect, al);
    }

    /// An album or single, subtitled with its year and kind (the artist is already known).
    fn release_card(&mut self, ui: &mut Ui, rect: Rect, al: &Album) {
        let key = format!("album:{}", al.id);
        let here = self.is_ctx(&key);
        let kind = match (al.album_group.as_str(), al.album_type.as_str()) {
            ("appears_on", _) => al.artists.first().map(|a| a.name.clone()).unwrap_or_default(),
            (_, "single") if al.total_tracks > 3 => "EP".into(),
            (_, t) => capitalize(t),
        };
        let sub = [al.year().to_owned(), kind].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let img = model::pick_image(&al.images, 300);
        let r = self.card(
            ui,
            rect,
            Id::unique(("release", &al.id)),
            img.as_deref(),
            false,
            &al.name,
            &sub,
            Some((key, here)),
        );
        if r.clicked() {
            self.acts.push(Act::Go(Route::Album(al.id.clone())));
        }
    }

    fn artist_all_songs(&mut self, ui: &mut Ui, a: &ArtistPage) {
        let id = a.artist.id.clone();
        let Some(songs) = self.artist_songs.remove(&id) else {
            if self.artist_songs_requested.insert(id.clone()) {
                self.be.send(Cmd::ArtistSongs(id));
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
            let t = ui.input(|i| i.time);
            spinner(ui.painter(), pos2(r.left() + 12.0, r.center().y), 9.0, t, ACCENT_HOT);
            let n = a.albums.len();
            ui.painter().text(
                pos2(r.left() + 34.0, r.center().y),
                Align2::LEFT_CENTER,
                format!("Gathering every song from {n} releases…"),
                body(14.0),
                DIM,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(30));
            return;
        };

        let q = self.artist_view.filter.trim().to_lowercase();
        let mut list: Vec<Track> = songs
            .iter()
            .filter(|t| {
                q.is_empty()
                    || t.name.to_lowercase().contains(&q)
                    || t.album.as_ref().is_some_and(|al| al.name.to_lowercase().contains(&q))
            })
            .cloned()
            .collect();
        match self.artist_view.sort {
            SongSort::Newest => {}
            // Stable, so each release keeps its own track order.
            SongSort::Oldest => list.sort_by_cached_key(|t| t.album.as_ref().map(|a| a.release_date.clone())),
            SongSort::Title => list.sort_by_cached_key(|t| t.name.to_lowercase()),
        }

        let key = format!("artist-songs:{id}");
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(124.0, 40.0), Sense::hover());
            if accent_pill(ui, r, "Play all", Id::unique(("artist-play-all", &id))).clicked() && !list.is_empty() {
                self.acts.push(Act::Play { key: key.clone(), tracks: list.clone(), index: 0 });
            }
            ui.add_space(14.0);
            let count = if q.is_empty() {
                format!("{} songs", songs.len())
            } else {
                format!("{} of {} songs", list.len(), songs.len())
            };
            ui.label(egui::RichText::new(count).font(semi(14.0)).color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("artist-sort")
                    .width(130.0)
                    .selected_text(self.artist_view.sort.label())
                    .show_ui(ui, |ui| {
                        for s in SongSort::ALL {
                            ui.selectable_value(&mut self.artist_view.sort, s, s.label());
                        }
                    });
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.artist_view.filter)
                        .hint_text("Filter songs or albums")
                        .desired_width(220.0)
                        .margin(Margin::symmetric(10, 8)),
                );
            });
        });
        ui.add_space(12.0);
        if list.is_empty() {
            ui.label(egui::RichText::new("No songs match.").font(body(13.0)).color(DIMMER));
        } else {
            self.track_list(ui, &key, &list, ListOpts { album: true, art: true, header: true, numbers: true });
        }
        self.artist_songs.insert(id, songs);
    }

    fn artist_discography(&mut self, ui: &mut Ui, a: &ArtistPage) {
        let present: Vec<(&'static str, &'static str)> =
            GROUPS.into_iter().filter(|(g, _)| a.albums.iter().any(|al| al.album_group == *g)).collect();
        let mut labels = vec!["All"];
        labels.extend(present.iter().map(|(_, l)| *l));
        let cur = self.artist_view.group.and_then(|g| present.iter().position(|(x, _)| *x == g)).map_or(0, |i| i + 1);
        if let Some(i) = chip_row(ui, &labels, cur, "artist-group") {
            self.artist_view.group = if i == 0 { None } else { Some(present[i - 1].0) };
        }
        ui.add_space(20.0);
        let mut items: Vec<Album> =
            a.albums.iter().filter(|al| self.artist_view.group.is_none_or(|g| al.album_group == g)).cloned().collect();
        items.sort_by(|x, y| y.release_date.cmp(&x.release_date));
        if items.is_empty() {
            ui.label(egui::RichText::new("No releases found.").font(body(13.0)).color(DIMMER));
            return;
        }
        self.card_grid(ui, &items, |s, ui, rect, _i, al| s.release_card(ui, rect, al));
    }
}

/// The main colour of a cover or photo, once its small copy has loaded (kept per URL).
pub(crate) fn art_tint(ui: &Ui, url: &str) -> Option<Color32> {
    let id = Id::unique(("art-tint", url));
    if let Some(c) = ui.data(|d| d.get_temp::<Color32>(id)) {
        return Some(c);
    }
    let Ok(egui::load::ImagePoll::Ready { image }) =
        ui.ctx().try_load_image(&crate::art::art_uri(url, 48.0), egui::SizeHint::default())
    else {
        return None;
    };
    let p = palette_of(&image)[0];
    let c = Color32::from_rgb((p[0] * 255.0) as u8, (p[1] * 255.0) as u8, (p[2] * 255.0) as u8);
    ui.data_mut(|d| d.insert_temp(id, c));
    Some(c)
}

/// A section heading, with an optional link on the right; true when the link is clicked.
pub(crate) fn section_head(ui: &mut Ui, title: &str, link_text: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).font(heavy(20.0)).color(TEXT));
        if let Some(t) = link_text {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clicked = link(ui, t).clicked();
            });
        }
    });
    ui.add_space(12.0);
    clicked
}
