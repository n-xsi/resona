//! Artist page: the artist's banner, photo and numbers, then tabs for an overview, every song
//! they're on, and their full discography.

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
    /// Bring the tabs to the top of the view on the next frame (after "Show all").
    scroll_to_tabs: bool,
}

/// Release groups as Spotify names them, with their headings.
const GROUPS: [(&str, &str); 4] =
    [("album", "Albums"), ("single", "Singles & EPs"), ("compilation", "Compilations"), ("appears_on", "Appears on")];

impl ArtistView {
    /// Open artist `id` on a tab (songs, discography; anything else is the overview).
    pub(crate) fn on_tab(id: &str, tab: &str) -> Self {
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
        let tabs_top = ui.cursor().top();
        if std::mem::take(&mut self.artist_view.scroll_to_tabs) {
            let r = Rect::from_min_size(pos2(ui.cursor().left(), tabs_top - 16.0), vec2(1.0, 34.0));
            ui.scroll_to_rect(r, Some(egui::Align::Min));
        }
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

    /// The artist's banner across the top of the page, out to its edges, melting into it behind
    /// their portrait, name and buttons. Without a banner, their photo's colours take its place.
    fn artist_header(&mut self, ui: &mut Ui, a: &ArtistPage, key: &str) {
        let w = ui.available_width();
        let d = (w * 0.22).clamp(96.0, 188.0);
        let gap = if w >= 700.0 { 30.0 } else { 20.0 };
        let tw = w - d - gap;
        // On one line when it fits, else one fact per line.
        let facts = Self::artist_facts(a);
        let one = facts.join("  •  ");
        let facts = if text_width(ui, &one, semi(14.0)) <= tw { one } else { facts.join("\n") };
        let facts = ui.painter().layout(facts, semi(14.0), Color32::from_white_alpha(200), tw);
        let fs = fit_title(ui, &a.artist.name, tw, 72.0);
        let title_h = line_galley(ui, &a.artist.name, heavy(fs), TEXT, tw).size().y;
        let block = title_h + 6.0 + facts.size().y + 20.0 + 44.0;
        let photo = model::pick_image(&a.artist.images, 640);
        // Most of the banner shows above the portrait.
        let above = if a.extra.banner.is_some() { d * 0.85 } else { 36.0 };
        let hero_h = block.max(d);
        let (rect, _) = ui.allocate_exact_size(vec2(w, above + hero_h + 8.0), Sense::hover());
        let hero = Rect::from_min_size(pos2(rect.left(), rect.top() + above), vec2(w, hero_h));

        let page = ui.clip_rect();
        let back = Rect::from_min_max(
            pos2(page.left(), rect.top() - 4.0),
            pos2(page.right(), hero.bottom() + if a.extra.banner.is_some() { 48.0 } else { 90.0 }),
        );
        if ui.is_rect_visible(back) {
            let t = (hero.top() - back.top()) / back.height();
            self.banner(ui, back, t, a.extra.banner.as_deref(), photo.as_deref());
        }

        let pr = Rect::from_min_size(pos2(hero.left(), hero.center().y - d / 2.0), vec2(d, d));
        ui.painter().add(
            egui::epaint::Shadow { offset: [0, 8], blur: 32, spread: 0, color: Color32::from_black_alpha(110) }
                .as_shape(pr, (d / 2.0) as u8),
        );
        art(ui, pr, photo.as_deref(), (d / 2.0) as u8, ic::PERSON);
        let left = pr.right() + gap;
        let mut y = hero.center().y - block / 2.0;
        hero_title(ui, pos2(left, y), &a.artist.name, tw, 72.0);
        y += title_h + 6.0;
        let fh = facts.size().y;
        ui.painter().galley(pos2(left, y), facts, TEXT);
        y += fh + 20.0;

        self.hero_buttons(ui, pos2(left, y), key, &a.top, "Play");
        let r = Rect::from_min_size(pos2(left + 124.0 + 34.0 * 2.0 + 12.0, y), vec2(104.0, 44.0));
        // (The All songs tab is right below when there's no room for it here.)
        if r.right() <= hero.right() && ghost_pill(ui, r, "All songs", Id::unique(("artist-all", key))).clicked() {
            self.artist_view.tab = ArtistTab::Songs;
            self.artist_view.scroll_to_tabs = true;
        }
    }

    /// Paint a banner in `rect`: sharp at the top, then more and more blurred and dimmed from `t`
    /// (0..1 down the rect), and gone at the bottom. `photo` is used for its colours if there's no
    /// banner.
    fn banner(&mut self, ui: &Ui, rect: Rect, t: f32, url: Option<&str>, photo: Option<&str>) {
        let p = ui.painter();
        let from = |t0: f32, t1: f32| move |y: f32| smooth((y - t0) / (t1 - t0).max(0.01));
        let white = Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV);
        let shade = |alpha: &dyn Fn(f32) -> f32| {
            strips(p, rect, egui::TextureId::default(), white, BG, alpha);
        };
        let Some(url) = url else {
            let Some([_, wash]) = photo.and_then(|u| self.wash(ui, u, 48.0, [0.02, 0.16])) else { return };
            strips(p, rect, wash.id(), cover_uv(wash.resolution_vec2(), rect), Color32::WHITE, |_| 1.0);
            shade(&|y| egui::lerp(0.42..=1.0, smooth(y)));
            return;
        };
        let Some((tex, shown)) = art_texture(ui, url, rect.width()) else { return };
        // Faces are mostly in the upper half: keep more of the top than of the bottom.
        let crop = |size: Vec2| {
            let uv = cover_uv(size, rect);
            uv.translate(vec2(0.0, uv.top() * (0.35 / 0.5 - 1.0)))
        };
        let soft = self.wash(ui, url, 256.0, [0.012, 0.05]);
        strips(p, rect, tex.id, crop(tex.size), Color32::WHITE, |_| shown);
        if let Some([light, heavy]) = soft {
            let (a, b) = (from(t - 0.12, t + 0.12), from(t + 0.1, t + 0.4));
            strips(p, rect, light.id(), crop(light.resolution_vec2()), Color32::WHITE, |y| a(y) * shown);
            strips(p, rect, heavy.id(), crop(heavy.resolution_vec2()), Color32::WHITE, |y| b(y) * shown);
        }
        let (deep, gone) = (from(0.1, t + 0.2), from(t + 0.15, 1.0));
        shade(&|y| egui::lerp(egui::lerp(0.18..=0.62, deep(y))..=1.0, gone(y)));
    }

    /// Two blurred copies of a picture, made from a version `px` wide: lightly and heavily blurred
    /// (`sigma`, as fractions of its width). `None` while it loads.
    fn wash(&mut self, ui: &Ui, url: &str, px: f32, sigma: [f32; 2]) -> Option<[egui::TextureHandle; 2]> {
        if let Some((_, w)) = self.washes.iter().find(|(u, _)| u == url) {
            return Some(w.clone());
        }
        let Ok(egui::load::ImagePoll::Ready { image }) =
            ui.ctx().try_load_image(&crate::art::art_uri(url, px), egui::SizeHint::default())
        else {
            return None;
        };
        let w = sigma.map(|s| ui.ctx().load_texture("wash", blurred(&image, s), egui::TextureOptions::LINEAR));
        // A few are kept, for going back and forth between artists.
        if self.washes.len() >= 6 {
            drop(self.washes.remove(0));
        }
        self.washes.push((url.to_owned(), w.clone()));
        Some(w)
    }

    /// The line under the name: listeners and followers when they're known, else genres and how
    /// much they've released.
    fn artist_facts(a: &ArtistPage) -> Vec<String> {
        let x = &a.extra;
        let mut out: Vec<String> = [(x.monthly_listeners, "monthly listeners"), (x.followers, "followers")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, what)| format!("{} {what}", thousands(n)))
            .collect();
        if out.is_empty() {
            out.extend(a.artist.genres.iter().take(2).map(|g| capitalize(g)));
            for (group, one, many) in [("album", "album", "albums"), ("single", "single or EP", "singles & EPs")] {
                let n = a.albums.iter().filter(|al| al.album_group == group).count();
                if n > 0 {
                    out.push(format!("{n} {}", if n == 1 { one } else { many }));
                }
            }
        }
        out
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
            s.track_list(
                ui,
                key,
                &top,
                ListOpts { album: false, art: true, header: false, numbers: true, edit: false },
            );
            if a.top.len() > 5 {
                ui.add_space(6.0);
                let label = if s.artist_view.more { "Show less" } else { "Show more" };
                if link(ui, label).clicked() {
                    s.artist_view.more = !s.artist_view.more;
                }
            }
        };
        match &latest {
            Some(al) if w >= 640.0 => {
                let gap = 32.0;
                let rw = (w * 0.3).clamp(200.0, 280.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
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
                    self.latest_row(ui, al);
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
                self.artist_view.scroll_to_tabs = true;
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

    /// The newest release as a wide row (cover beside its name), for narrow windows.
    fn latest_row(&mut self, ui: &mut Ui, al: &Album) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(520.0), 104.0), Sense::hover());
        let id = Id::unique(("latest-row", &al.id));
        let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hov = hover_ok(ui) && resp.hovered();
        ui.painter().rect_filled(r, R_CARD, if hov { RAISED } else { PANEL });
        let a = Rect::from_min_size(r.min, vec2(r.height(), r.height()));
        art(ui, a, model::pick_image(&al.images, 120).as_deref(), R_CARD, ic::NOTE);
        let tx = a.right() + 16.0;
        let tw = r.right() - tx - 64.0;
        let g = line_galley(ui, &al.name, semi(16.0), TEXT, tw);
        let gh = g.size().y;
        ui.painter().galley(pos2(tx, r.center().y - gh - 2.0), g, TEXT);
        let kind =
            if al.album_type == "single" && al.total_tracks > 3 { "EP".into() } else { capitalize(&al.album_type) };
        let sub = [al.year().to_owned(), kind].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        ui.painter().text(pos2(tx, r.center().y + 4.0), Align2::LEFT_TOP, sub, body(13.0), DIM);
        let key = format!("album:{}", al.id);
        let here = self.is_ctx(&key);
        let playing = here && self.pb.playing;
        if (hov || playing) && play_dot(ui, pos2(r.right() - 34.0, r.center().y), 40.0, playing, id.with("p")).clicked()
        {
            self.acts.push(if here { Act::Cmd(Cmd::TogglePause) } else { Act::PlayKey(key) });
            return;
        }
        if resp.clicked() {
            self.acts.push(Act::Go(Route::Album(al.id.clone())));
        }
    }

    /// An album or single, subtitled with its year and kind (the artist is already known).
    pub(crate) fn release_card(&mut self, ui: &mut Ui, rect: Rect, al: &Album) {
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
            self.track_list(
                ui,
                &key,
                &list,
                ListOpts { album: true, art: true, header: true, numbers: true, edit: false },
            );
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

/// 1234567 -> "1,234,567"
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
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

#[cfg(test)]
mod tests {
    #[test]
    fn thousands() {
        for (n, s) in [(7, "7"), (999, "999"), (1000, "1,000"), (1_234_567, "1,234,567")] {
            assert_eq!(super::thousands(n), s);
        }
    }
}
