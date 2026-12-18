//! Home page: a greeting, shortcuts to recent places, and shelves.

use crate::ui::*;

/// What connecting gives and what it means, for Home and Settings.
pub(crate) const CONNECT_INFO: &str = "Connect Spotify's own home page to get its shelves and the playlists it makes \
    for you, plus artist banners and Spotify's lyrics. This signs in the way Spotify's desktop app does, in your \
    browser. Spotify doesn't support that for other apps: it can stop working, and Spotify could act against \
    accounts that use it.";

/// Height of a shortcut tile.
const TILE_H: f32 = 56.0;
const TILE_GAP: f32 = 10.0;

impl App {
    pub(crate) fn page_home(&mut self, ui: &mut Ui) {
        let Some(home) = self.home.take() else {
            return home_skeleton(ui);
        };
        ui.add_space(8.0);
        let name = self.me.as_ref().map(|m| m.display_name.clone()).unwrap_or_default();
        ui.label(egui::RichText::new(greeting(&name)).font(heavy(30.0)).color(TEXT));
        ui.add_space(20.0);

        let mut jump = self.jump_items(&home.jump);
        let w = ui.available_width();
        let cols = if w >= 820.0 { 4 } else { 2 };
        // Whole rows only: 8 tiles in four columns, 6 in two.
        let keep = jump.len().min(cols * if cols == 4 { 2 } else { 3 });
        jump.truncate(if keep >= cols { keep - keep % cols } else { keep });
        if !jump.is_empty() {
            let rows = jump.len().div_ceil(cols);
            let h = rows as f32 * TILE_H + (rows as f32 - 1.0) * TILE_GAP;
            let r = Rect::from_min_size(ui.cursor().min, vec2(w, h));
            if ui.is_rect_visible(r) {
                self.place(ui, r, |s, ui| s.jump_grid(ui, r, &jump, cols));
            }
            ui.advance_cursor_after_rect(r);
            ui.add_space(40.0);
        }

        // Spotify's own shelves, then Resona's for what those don't have.
        let shelves = std::mem::take(&mut self.shelves);
        for s in &shelves {
            self.home_section(ui, &s.title, |app, ui| app.spotify_cards(ui, &s.title, &s.cards));
        }
        if shelves.is_empty() {
            self.connect_offer(ui);
        }
        let has = |title: &str| shelves.iter().any(|s| s.title.eq_ignore_ascii_case(title));

        let recent: &[Track] = if home.recent.is_empty() { &home.top_tracks } else { &home.recent };
        if !recent.is_empty() && !has("Recently played") {
            self.home_section(ui, "Recently played", |s, ui| s.track_cards(ui, "recent", recent));
        }
        if !home.top_artists.is_empty() && !has("Your top artists") {
            self.home_section(ui, "Your top artists", |s, ui| s.artist_cards(ui, &home.top_artists));
        }
        if !home.top_tracks.is_empty() && !home.recent.is_empty() && !has("On repeat") {
            self.home_section(ui, "On repeat", |s, ui| s.track_cards(ui, "top", &home.top_tracks));
        }
        if !home.albums.is_empty() {
            self.home_section(ui, "Saved albums", |s, ui| s.album_cards(ui, &home.albums));
        }
        if !home.all_time.is_empty() {
            self.home_section(ui, "All-time favorites", |s, ui| s.track_cards(ui, "alltime", &home.all_time));
        }
        if self.library.len() > 1 && !has("Your playlists") {
            let pls: Vec<Playlist> = self.library.iter().take(16).cloned().collect();
            self.home_section(ui, "Your playlists", |s, ui| s.playlist_cards(ui, &pls));
        }
        self.shelves = shelves;
        self.home = Some(home);
    }

    /// Offer Spotify's own shelves, until they're connected or turned down.
    fn connect_offer(&mut self, ui: &mut Ui) {
        if self.desktop == DesktopState::On || (self.desktop == DesktopState::Off && !self.settings.offer_connect) {
            return;
        }
        let waiting = self.desktop == DesktopState::Waiting;
        Frame::new().fill(PANEL).corner_radius(R_PANEL).inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("Daily Mix, Discover Weekly and more").font(heavy(18.0)).color(TEXT));
            ui.add_space(6.0);
            ui.add(egui::Label::new(egui::RichText::new(CONNECT_INFO).font(body(13.5)).color(DIM)).wrap());
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                self.connect_button(ui);
                if waiting {
                    ui.label(egui::RichText::new("Finish signing in in your browser.").font(body(13.5)).color(DIM));
                } else if pill(ui, "Not now", vec2(92.0, 34.0), true, false).clicked() {
                    self.settings.offer_connect = false;
                    self.be.send(Cmd::ApplySettings(self.settings.clone()));
                    self.toasts.push(("You can connect it later under Settings > Account.".into(), Instant::now()));
                }
            });
        });
        ui.add_space(32.0);
    }

    /// Connect, cancel or disconnect the extra Spotify sign-in, whichever comes next.
    pub(crate) fn connect_button(&mut self, ui: &mut Ui) {
        let (label, w, main, cmd) = match self.desktop {
            DesktopState::Off => ("Connect", 100.0, true, Cmd::DesktopLogin),
            DesktopState::Waiting => ("Cancel", 92.0, false, Cmd::DesktopCancel),
            DesktopState::On => ("Disconnect", 112.0, false, Cmd::DesktopLogout),
        };
        if pill(ui, label, vec2(w, 34.0), true, main).clicked() {
            self.be.send(cmd);
        }
    }

    /// A shelf heading straight on the page, with no panel around it.
    fn home_section(&mut self, ui: &mut Ui, title: &str, add: impl FnOnce(&mut Self, &mut Ui)) {
        self.rail_head(ui, title);
        add(self, ui);
        ui.add_space(28.0);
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
        let c = rect;
        if items.is_empty() {
            return;
        }
        let gap = TILE_GAP;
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
            ui.painter().rect_filled(r, R_CARD, if hov { RAISED } else { PANEL });
            // Art fills the tile's left edge.
            let a = Rect::from_min_size(r.min, vec2(th, th));
            if it.key == "liked" {
                ui.painter().rect_filled(a, CornerRadius { nw: R_CARD, sw: R_CARD, ne: 0, se: 0 }, ACCENT);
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
                    if it.key.starts_with("artist:") { (a.width() / 2.0) as u8 } else { R_CARD },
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
    bar(0.0, 12.0, 260.0, 28.0);
    let cols = if w >= 820.0 { 4 } else { 2 };
    let tw = (w - TILE_GAP * (cols as f32 - 1.0)) / cols as f32;
    for i in 0..8 {
        let r = Rect::from_min_size(
            o + vec2((i % cols) as f32 * (tw + TILE_GAP), 64.0 + (i / cols) as f32 * (TILE_H + TILE_GAP)),
            vec2(tw, TILE_H),
        );
        p.rect_filled(r, R_CARD, PANEL);
    }
    let y = 64.0 + (8 / cols) as f32 * (TILE_H + TILE_GAP) + 30.0;
    bar(0.0, y, 180.0, 20.0);
    let cw = 170.0;
    let mut x = 0.0;
    while x + cw <= w {
        p.rect_filled(Rect::from_min_size(o + vec2(x, y + 36.0), vec2(cw, cw)), R_CARD, PANEL);
        x += cw + 18.0;
    }
    ui.allocate_space(vec2(w, y + 36.0 + cw + 60.0));
}
