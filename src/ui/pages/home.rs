//! Home page: the featured banner, recent shortcuts and shelves.

use crate::ui::*;

/// Narrowest the banner's text column gets: enough for the title and the button row.
const HERO_TEXT_MIN: f32 = 300.0;
/// Smaller than this, the banner drops its cover.
const HERO_ART_MIN: f32 = 150.0;
/// The banner's usual height; it grows when a title needs more.
const HERO_H: f32 = 296.0;
/// From the banner's top to the title: greeting, then the overline.
const HERO_TOP: f32 = 30.0 + 34.0 + 24.0;
/// From the top of the button row to the banner's bottom: buttons, gap, rotation bars.
const HERO_BOTTOM: f32 = 44.0 + 22.0 + 30.0;

impl App {
    pub(crate) fn page_home(&mut self, ui: &mut Ui) {
        let Some(home) = self.home.take() else {
            return home_skeleton(ui);
        };
        let (picks, sub, pick_key) = if !home.top_tracks.is_empty() {
            (home.top_tracks.iter().take(5).cloned().collect::<Vec<_>>(), "On repeat lately", "top")
        } else {
            (home.recent.iter().take(5).cloned().collect::<Vec<_>>(), "Jump back in", "recent")
        };
        if !picks.is_empty() {
            self.home_hero(ui, &picks, sub, pick_key);
            ui.add_space(10.0);
        }

        // Jump back in beside recently played; stacked when the window is narrow.
        let w = ui.available_width();
        let gap = 18.0;
        let recent: &[Track] = if home.recent.is_empty() { &home.top_tracks } else { &home.recent };
        let h = 52.0 + 5.0 * 56.0 + 12.0;
        let jump = self.jump_items(&home.jump);
        if w >= 760.0 {
            let lw = (w * 0.46).max(300.0);
            let origin = ui.cursor().min;
            let lrect = Rect::from_min_size(origin, vec2(lw, h));
            let rrect = Rect::from_min_size(origin + vec2(lw + gap, 0.0), vec2(w - lw - gap, h));
            if ui.is_rect_visible(lrect.union(rrect)) {
                self.place(ui, lrect, |s, ui| s.jump_grid(ui, lrect, &jump, 2));
                self.place(ui, rrect, |s, ui| s.chart_panel(ui, rrect, "Recently played", "recent", recent));
            }
            ui.advance_cursor_after_rect(lrect.union(rrect));
            ui.add_space(gap);
        } else {
            let gh = 52.0 + 4.0 * 62.0 + 12.0;
            let jr = Rect::from_min_size(ui.cursor().min, vec2(w, gh));
            self.place(ui, jr, |s, ui| s.jump_grid(ui, jr, &jump, 2));
            ui.advance_cursor_after_rect(jr);
            ui.add_space(gap);
            let rr = Rect::from_min_size(ui.cursor().min, vec2(w, h));
            self.place(ui, rr, |s, ui| s.chart_panel(ui, rr, "Recently played", "recent", recent));
            ui.advance_cursor_after_rect(rr);
            ui.add_space(gap);
        }

        if !home.top_artists.is_empty() {
            self.panel(ui, "Your top artists", |s, ui| s.artist_cards(ui, &home.top_artists));
        }
        if !home.all_time.is_empty() {
            self.panel(ui, "All-time favorites", |s, ui| s.track_cards(ui, "alltime", &home.all_time));
        }
        if !home.albums.is_empty() {
            self.panel(ui, "Saved albums", |s, ui| s.album_cards(ui, &home.albums));
        }
        if self.library.len() > 1 {
            let pls: Vec<Playlist> = self.library.iter().take(16).cloned().collect();
            self.panel(ui, "Your playlists", |s, ui| s.playlist_cards(ui, &pls));
        }
        self.home = Some(home);
    }

    /// Draw into `rect` without moving the parent's cursor (the caller reserves the space).
    pub(crate) fn place(&mut self, ui: &mut Ui, rect: Rect, f: impl FnOnce(&mut Self, &mut Ui)) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        f(self, &mut child);
    }

    /// Up to 8 places for the "Jump back in" grid: recently played first, then Liked Songs and
    /// your playlists to fill it.
    pub(crate) fn jump_items(&self, jump: &[Shortcut]) -> Vec<Shortcut> {
        let mut out: Vec<Shortcut> = jump.iter().take(8).cloned().collect();
        let liked =
            Shortcut { key: "liked".into(), title: "Liked Songs".into(), subtitle: "Your library".into(), image: None };
        let pad = std::iter::once(liked).chain(self.library.iter().map(|p| Shortcut {
            key: format!("playlist:{}", p.id),
            title: p.name.clone(),
            subtitle: format!("Playlist · {}", p.owner.display_name),
            image: model::pick_image(&p.images, 120),
        }));
        for s in pad {
            if out.len() >= 8 {
                break;
            }
            if !out.iter().any(|o| o.key == s.key) {
                out.push(s);
            }
        }
        out
    }

    /// Compact art + name tiles; click opens, the play button starts it.
    pub(crate) fn jump_grid(&mut self, ui: &mut Ui, rect: Rect, items: &[Shortcut], cols: usize) {
        let c = panel_box(ui, rect, "Jump back in");
        if items.is_empty() {
            return;
        }
        let gap = 10.0;
        let rows = items.len().div_ceil(cols).max(1);
        let tw = (c.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let th = ((c.height() - gap * (rows as f32 - 1.0)) / rows as f32).clamp(48.0, 68.0);
        for (i, it) in items.iter().enumerate() {
            let r = snap(
                ui,
                Rect::from_min_size(
                    c.min + vec2((i % cols) as f32 * (tw + gap), (i / cols) as f32 * (th + gap)),
                    vec2(tw, th),
                ),
            );
            let resp =
                ui.interact(r, Id::unique(("jump", &it.key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let hov = hover_ok(ui) && resp.hovered();
            ui.painter().rect_filled(r, R_CARD, if hov { HOVER } else { RAISED });
            let a = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(th - 12.0, th - 12.0));
            if it.key == "liked" {
                ui.painter().rect_filled(a, 6, ACCENT);
                ui.painter().text(
                    a.center(),
                    Align2::CENTER_CENTER,
                    ic::HEART_FILL,
                    icon(a.height() * 0.4),
                    Color32::WHITE,
                );
            } else {
                art(
                    ui,
                    a,
                    it.image.as_deref(),
                    if it.key.starts_with("artist:") { (a.width() / 2.0) as u8 } else { 6 },
                    ic::NOTE,
                );
            }
            let here = self.is_ctx(&it.key);
            let playing = here && self.pb.playing;
            let show_btn = hov || playing;
            let tx = a.right() + 12.0;
            let text_w = r.right() - tx - if show_btn { 48.0 } else { 12.0 };
            let g = line_galley(ui, &it.title, semi(13.5), if here { ACCENT_HOT } else { TEXT }, text_w);
            let gh = g.size().y;
            let col = if here { ACCENT_HOT } else { TEXT };
            ui.painter().galley(pos2(tx, r.center().y - gh - 1.0), g, col);
            let g = line_galley(ui, &it.subtitle, body(11.5), DIM, text_w);
            ui.painter().galley(pos2(tx, r.center().y + 2.0), g, DIM);
            if show_btn
                && play_dot(ui, pos2(r.right() - 26.0, r.center().y), 32.0, playing, Id::unique(("jump-play", &it.key)))
                    .clicked()
            {
                self.acts.push(if here { Act::Cmd(Cmd::TogglePause) } else { Act::PlayKey(it.key.clone()) });
                continue;
            }
            if resp.clicked() {
                if let Some(rt) = Route::from_key(&it.key) {
                    self.acts.push(Act::Go(rt));
                }
            }
        }
    }

    /// The home banner: a panel like the others, the cover sharp on the right, and a row of
    /// bars for the rotating picks. The cover's colour only tints the panel faintly.
    pub(crate) fn home_hero(&mut self, ui: &mut Ui, picks: &[Track], overline: &str, key: &str) {
        let n = picks.len();
        let w = ui.available_width();

        // Columns. The text keeps at least HERO_TEXT_MIN; the cover shrinks to make room and is
        // left out when it would get too small to be worth showing.
        let (pad, gap, inset) = (34.0, 40.0, 26.0);
        let side = (HERO_H - 2.0 * inset).min(w - pad - HERO_TEXT_MIN - gap - inset);
        let show_art = side >= HERO_ART_MIN;
        let tw = if show_art { w - pad - side - gap - inset } else { w - 2.0 * pad };

        // Height: enough for the tallest pick's text above the buttons, so nothing overlaps and
        // the banner keeps one height while it rotates.
        let text_h = picks
            .iter()
            .map(|t| {
                let title = line_galley(ui, &t.name, heavy(fit_title(ui, &t.name, tw, 50.0)), TEXT, tw).size().y;
                let artist = line_galley(ui, &t.artist_line(), semi(17.0), TEXT, tw).size().y;
                let meta = line_galley(ui, "Album  ·  2024", body(13.5), DIM, tw).size().y;
                HERO_TOP + title + 4.0 + artist + 2.0 + meta
            })
            .fold(0.0, f32::max);
        let h = HERO_H.max(text_h + 22.0 + HERO_BOTTOM);
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let hovering = ui.rect_contains_pointer(rect);
        // Rotate through the picks unless the pointer is on the banner.
        let every = Duration::from_secs(9);
        if hovering {
            self.hero_at = Instant::now();
        } else if self.hero_at.elapsed() >= every {
            self.hero_idx = (self.hero_idx + 1) % n;
            self.hero_at = Instant::now();
        }
        ui.ctx().request_repaint_after(every.saturating_sub(self.hero_at.elapsed()) + Duration::from_millis(30));
        let idx = self.hero_idx % n;
        let t = picks[idx].clone();
        let url = t.image(640);

        // Flat panel, eased towards a faint tint of the cover's main colour.
        let target = url.as_deref().and_then(|u| self.palette_for(ui.ctx(), u)).unwrap_or(DEFAULT_PALETTE)[0];
        let k = (ui.ctx().input(|i| i.stable_dt) * 6.0).min(1.0);
        let mut moving = false;
        for c in 0..3 {
            moving |= (self.hero_pal[0][c] - target[c]).abs() > 0.002;
            self.hero_pal[0][c] += (target[c] - self.hero_pal[0][c]) * k;
        }
        if moving {
            ui.ctx().request_repaint();
        }
        let tint = {
            let c = self.hero_pal[0];
            let hi = c[0].max(c[1]).max(c[2]).max(0.01);
            let c = c.map(|v| v / hi * 0.55);
            Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
        };
        ui.painter().rect_filled(rect, R_PANEL, lerp_color(PANEL, tint, 0.10));

        let left = rect.left() + pad;
        if show_art {
            let img =
                Rect::from_min_size(pos2(rect.right() - side - inset, rect.center().y - side / 2.0), vec2(side, side));
            ui.painter().add(
                egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(110) }
                    .as_shape(img, R_ART),
            );
            art(ui, img, url.as_deref(), R_ART, ic::NOTE);
        }
        let mut y = rect.top() + 30.0;
        let hello = greeting(self.me.as_ref().map(|m| m.display_name.as_str()).unwrap_or(""));
        let g = line_galley(ui, &hello, semi(14.0), DIM, tw);
        ui.painter().galley(pos2(left, y), g, DIM);
        y += 34.0;
        overline_at(ui, pos2(left, y), &overline.to_uppercase());
        y += 24.0;
        y += hero_title(ui, pos2(left, y), &t.name, tw, 50.0);
        let g = line_galley(ui, &t.artist_line(), semi(17.0), TEXT, tw);
        let gh = g.size().y;
        ui.painter().galley(pos2(left, y), g, TEXT);
        y += gh + 2.0;
        let mut meta = Vec::new();
        if let Some(al) = &t.album {
            meta.push(al.name.clone());
            if !al.year().is_empty() {
                meta.push(al.year().to_owned());
            }
        }
        if t.duration_ms > 0 {
            meta.push(model::fmt_ms(t.duration_ms));
        }
        let g = line_galley(ui, &meta.join("  ·  "), body(13.5), DIM, tw);
        ui.painter().galley(pos2(left, y), g, DIM);

        let here = self.cur_uri().as_deref() == Some(t.uri.as_str());
        let playing = here && self.pb.playing;
        let by = rect.bottom() - HERO_BOTTOM;
        let br = Rect::from_min_size(pos2(left, by), vec2(132.0, 44.0));
        if accent_pill(ui, br, if playing { "Pause" } else { "Listen Now" }, Id::unique("hero-listen")).clicked() {
            self.acts.push(if here {
                Act::Cmd(Cmd::TogglePause)
            } else {
                Act::Play { key: key.to_owned(), tracks: picks.to_vec(), index: idx }
            });
        }
        let mut cx = br.right() + 34.0;
        if !t.id.is_empty() {
            let saved = self.saved.get(&t.id).copied().unwrap_or(false);
            let glyph = if saved { ic::HEART_FILL } else { ic::HEART };
            let tip = if saved { "Remove from Liked Songs" } else { "Save to Liked Songs" };
            if outline_circle(ui, pos2(cx, br.center().y), 22.0, glyph, saved, Id::unique("hero-heart"), tip).clicked()
            {
                self.acts.push(Act::Cmd(Cmd::SetSaved(t.id.clone(), !saved)));
            }
            cx += 54.0;
        }
        if outline_circle(ui, pos2(cx, br.center().y), 22.0, ic::ADD, false, Id::unique("hero-queue"), "Add to queue")
            .clicked()
        {
            self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
        }

        // One bar per pick along the bottom; click to jump.
        if n > 1 {
            let bw = ((tw.min(260.0) - 6.0 * (n as f32 - 1.0)) / n as f32).max(10.0);
            let y = rect.bottom() - 30.0;
            for i in 0..n {
                let r = Rect::from_min_size(pos2(left + i as f32 * (bw + 6.0), y - 1.5), vec2(bw, 3.0));
                let hit = ui
                    .interact(r.expand2(vec2(0.0, 8.0)), Id::unique(("hero-bar", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(&picks[i].name);
                let col = if i == idx {
                    ACCENT_HOT
                } else if hit.hovered() {
                    DIM
                } else {
                    LINE_STRONG
                };
                ui.painter().rect_filled(r, 2, col);
                if hit.clicked() {
                    self.hero_idx = i;
                    self.hero_at = Instant::now();
                }
            }
        }
    }

    /// A panel with a numbered track list.
    pub(crate) fn chart_panel(&mut self, ui: &mut Ui, rect: Rect, title: &str, key: &str, tracks: &[Track]) {
        let c = panel_box(ui, rect, title);
        let fit = ((c.height() / 56.0).floor() as usize).max(1);
        let n = tracks.len().min(fit);
        if n == 0 {
            ui.painter().text(c.min + vec2(0.0, 8.0), Align2::LEFT_TOP, "Nothing yet.", body(13.0), DIMMER);
            return;
        }
        let list = Rect::from_min_max(c.min - vec2(8.0, 0.0), c.max + vec2(8.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            self.track_list(ui, key, &tracks[..n], ListOpts { album: false, art: true, header: false, numbers: true });
        });
    }
}

/// "Good evening, Sam" by local time.
pub(crate) fn greeting(name: &str) -> String {
    use chrono::Timelike;
    let part = match chrono::Local::now().hour() {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Up late",
    };
    match name.split_whitespace().next() {
        Some(n) if !n.is_empty() => format!("{part}, {n}"),
        _ => part.to_owned(),
    }
}

/// Placeholder shapes while the first home load is on its way.
pub(crate) fn home_skeleton(ui: &mut Ui) {
    let w = ui.available_width();
    let p = ui.painter().clone();
    let o = ui.cursor().min;
    let bar =
        |x: f32, y: f32, bw: f32, bh: f32| p.rect_filled(Rect::from_min_size(o + vec2(x, y), vec2(bw, bh)), 6, RAISED);
    bar(0.0, 30.0, 180.0, 16.0);
    bar(0.0, 74.0, (w * 0.45).min(520.0), 52.0);
    bar(0.0, 142.0, 240.0, 18.0);
    bar(0.0, 192.0, 132.0, 44.0);
    p.rect_filled(Rect::from_min_size(o + vec2(w - 330.0, 0.0), vec2(300.0, 300.0)), R_CARD, PANEL);
    let y = 318.0;
    let lw = w * 0.46;
    p.rect_filled(Rect::from_min_size(o + vec2(0.0, y), vec2(lw, 344.0)), R_PANEL, PANEL);
    p.rect_filled(Rect::from_min_size(o + vec2(lw + 18.0, y), vec2(w - lw - 18.0, 344.0)), R_PANEL, PANEL);
    for i in 0..4 {
        for j in 0..2 {
            let tw = (lw - 36.0 - 10.0) / 2.0;
            bar(18.0 + j as f32 * (tw + 10.0), y + 50.0 + i as f32 * 70.0, tw, 60.0);
        }
        bar(lw + 36.0, y + 54.0 + i as f32 * 56.0, 40.0, 40.0);
        bar(lw + 88.0, y + 60.0 + i as f32 * 56.0, (w - lw) * 0.4, 12.0);
    }
    ui.allocate_space(vec2(w, y + 344.0));
}
