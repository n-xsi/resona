//! Playlist, album and Liked Songs pages.

use crate::ui::*;

impl App {
    pub(crate) fn page_collection(&mut self, ui: &mut Ui, key: &str) {
        let Some(c) = self.colls.remove(key) else {
            ui.add_space(40.0);
            ui.label(egui::RichText::new("Loading…").color(DIMMER));
            return;
        };
        if c.kind == Some(Kind::Album) {
            self.page_album(ui, key, &c);
            self.colls.insert(key.to_owned(), c);
            return;
        }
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
                edit: c.kind == Some(Kind::Playlist) && c.complete && self.can_edit(&c.id),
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

impl App {
    /// An album: a header tinted with the cover's colour, the tracklist, its release details,
    /// then more from the same artist.
    fn page_album(&mut self, ui: &mut Ui, key: &str, c: &Collection) {
        // The album's own details travel with its tracks.
        let al = c.tracks.iter().find_map(|t| t.album.clone()).unwrap_or_default();
        let artist = c.artists.first().filter(|a| !a.id.is_empty()).cloned();
        // Load the artist too, for their photo and their other releases.
        if let Some(a) = &artist {
            let ak = format!("artist:{}", a.id);
            if !self.artists.contains_key(&ak) && self.requested.insert(ak) {
                self.be.send(Cmd::Artist(a.id.clone()));
            }
        }
        self.album_header(ui, key, c, &al);
        ui.add_space(28.0);

        if c.tracks.is_empty() && c.complete {
            ui.label(egui::RichText::new("Nothing here yet.").color(DIM));
        } else {
            let count = (c.total as usize).max(c.tracks.len());
            self.track_list(
                ui,
                key,
                &c.tracks,
                ListOpts { album: false, art: false, header: true, numbers: true, edit: false },
            );
            if !c.complete {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Loading {} of {}…", c.tracks.len(), count)).color(DIMMER));
            }
        }

        // Release details, small, like the back of a sleeve.
        let date = long_date(&al.release_date);
        if !date.is_empty() || !al.label.is_empty() {
            ui.add_space(22.0);
            if !date.is_empty() {
                ui.label(egui::RichText::new(format!("Released {date}")).font(semi(13.0)).color(DIM));
            }
            if !al.label.is_empty() {
                ui.add_space(2.0);
                ui.label(egui::RichText::new(&al.label).font(body(12.0)).color(DIMMER));
            }
        }

        if let Some(a) = &artist {
            let more: Vec<Album> = self
                .artists
                .get(&format!("artist:{}", a.id))
                .map(|p| {
                    let mut v: Vec<Album> = p
                        .albums
                        .iter()
                        .filter(|x| x.album_group != "appears_on" && x.id != c.id && x.name != c.title)
                        .cloned()
                        .collect();
                    v.sort_by(|x, y| y.release_date.cmp(&x.release_date));
                    v
                })
                .unwrap_or_default();
            if !more.is_empty() {
                ui.add_space(36.0);
                if section_head(ui, &format!("More by {}", a.name), Some("Discography")) {
                    self.artist_view = ArtistView::on_tab(&a.id, "discography");
                    self.acts.push(Act::Go(Route::Artist(a.id.clone())));
                }
                self.shelf(ui, &more, |s, ui, rect, _i, x| s.release_card(ui, rect, x));
            }
        }
        ui.add_space(12.0);
    }

    fn album_header(&mut self, ui: &mut Ui, key: &str, c: &Collection, al: &Album) {
        let w = ui.available_width();
        let pad = 30.0;
        let d = (w * 0.26).min(204.0);
        let col_w = 120.0;
        let left_x = pad + d + 34.0;
        let side = w - pad - col_w - 28.0 - left_x >= 320.0;
        let tw = if side { w - pad - col_w - 48.0 - left_x } else { w - pad - left_x };

        let kind = match al.album_type.as_str() {
            "single" if c.tracks.len() > 3 => "EP",
            "single" => "SINGLE",
            "compilation" => "COMPILATION",
            _ => "ALBUM",
        };
        let dur: u64 = c.tracks.iter().map(|t| t.duration_ms).sum();
        let count = (c.total as usize).max(c.tracks.len());
        let songs = format!("{count} song{}", if count == 1 { "" } else { "s" });
        let length = if c.complete && dur > 0 { fmt_length(dur) } else { String::new() };
        // Under the title when the numbers have no column of their own.
        let inline = [c.year.clone(), songs.clone(), length.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");

        let fs = fit_title(ui, &c.title, tw, 64.0);
        let title_h = wrap_galley(ui, &c.title, heavy(fs), TEXT, tw, 2).size().y + 4.0;
        let block = 24.0 + title_h + 10.0 + 28.0 + if side { 0.0 } else { 24.0 } + 22.0 + 44.0;
        let h = (block + 2.0 * pad).max(d + 2.0 * pad).max(if w >= 700.0 { 264.0 } else { 220.0 });
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let tint = c.image.as_deref().and_then(|u| art_tint(ui, u));
        let fill = tint.map(|t| lerp_color(PANEL, t, 0.30)).unwrap_or(PANEL);
        ui.painter().rect_filled(rect, R_PANEL, fill);
        let cover = Rect::from_min_size(pos2(rect.left() + pad, rect.center().y - d / 2.0), vec2(d, d));
        art(ui, cover, c.image.as_deref(), R_CARD, ic::ALBUM);

        let left = rect.left() + left_x;
        let mut y = rect.top() + (h - block) / 2.0;
        overline(ui, pos2(left, y), kind);
        y += 24.0;
        let g = wrap_galley(ui, &c.title, heavy(fs), TEXT, tw, 2);
        let gh = g.size().y;
        ui.painter().galley(pos2(left - fs * 0.03, y), g, TEXT);
        y += gh + 4.0 + 10.0;

        // The artists, each a link; the first with their photo when it's known.
        let mut x = left;
        let photo = c
            .artists
            .first()
            .and_then(|a| self.artists.get(&format!("artist:{}", a.id)))
            .and_then(|p| model::pick_image(&p.artist.images, 64));
        if let Some(u) = &photo {
            art(ui, Rect::from_min_size(pos2(x, y), vec2(28.0, 28.0)), Some(u), 14, ic::PERSON);
            x += 38.0;
        }
        for (i, a) in c.artists.iter().enumerate() {
            if i > 0 {
                let g = ui.painter().layout_no_wrap(", ".into(), semi(15.0), TEXT);
                let gw = g.size().x;
                ui.painter().galley(pos2(x, y + 14.0 - g.size().y / 2.0), g, TEXT);
                x += gw;
            }
            let g = ui.painter().layout_no_wrap(a.name.clone(), semi(15.0), TEXT);
            let r = Rect::from_min_size(pos2(x, y + 14.0 - g.size().y / 2.0), g.size());
            if r.right() > left + tw {
                break;
            }
            ui.painter().galley(r.min, g, TEXT);
            if !a.id.is_empty() {
                let resp = ui
                    .interact(r, Id::unique(("album-artist", key, i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, TEXT));
                }
                if resp.clicked() {
                    self.acts.push(Act::Go(Route::Artist(a.id.clone())));
                }
            }
            x = r.right();
        }
        y += 28.0;
        if !side && !inline.is_empty() {
            ui.painter().text(pos2(left, y + 6.0), Align2::LEFT_TOP, &inline, body(14.0), DIM);
            y += 24.0;
        }
        y += 22.0;
        self.hero_buttons(ui, pos2(left, y), key, &c.tracks, "Play");

        if side {
            let nums: Vec<(String, &str)> = [
                (c.year.clone(), "Released"),
                (count.to_string(), if count == 1 { "Song" } else { "Songs" }),
                (length, "Length"),
            ]
            .into_iter()
            .filter(|(n, _)| !n.is_empty())
            .collect();
            let x = rect.right() - pad - col_w;
            let line_col = tint.map(|t| lerp_color(fill, t, 0.7)).unwrap_or(LINE_STRONG);
            let each = 56.0;
            let total = each * nums.len() as f32 - 12.0;
            let top = rect.center().y - total / 2.0;
            ui.painter().vline(x - 28.0, (top - 6.0)..=(top + total + 6.0), Stroke::new(1.0, line_col));
            for (i, (n, l)) in nums.iter().enumerate() {
                let y = top + i as f32 * each;
                ui.painter().text(pos2(x, y), Align2::LEFT_TOP, n, heavy(24.0), TEXT);
                ui.painter().text(pos2(x, y + 29.0), Align2::LEFT_TOP, *l, body(12.5), DIM);
            }
        }
    }
}

/// "41 min" or "1 hr 12 min".
fn fmt_length(ms: u64) -> String {
    let m = (ms + 30_000) / 60_000;
    if m >= 60 { format!("{} hr {} min", m / 60, m % 60) } else { format!("{m} min") }
}

/// "2026-07-31" as "July 31, 2026"; a bare year stays as it is.
fn long_date(d: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut it = d.split('-');
    match (it.next(), it.next().and_then(|m| m.parse::<usize>().ok()), it.next().and_then(|x| x.parse::<u32>().ok())) {
        (Some(y), Some(m), Some(day)) if (1..=12).contains(&m) => format!("{} {day}, {y}", MONTHS[m - 1]),
        (Some(y), Some(m), None) if (1..=12).contains(&m) => format!("{} {y}", MONTHS[m - 1]),
        (Some(y), _, _) => y.to_owned(),
        _ => String::new(),
    }
}
