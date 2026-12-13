//! Lyrics and the full-screen "now playing" view, with its animated background built from the
//! cover's colours.

use crate::ui::*;

impl App {
    pub(crate) fn send_fullscreen(&mut self, ctx: &egui::Context) {
        if let Some(on) = self.fs_pending.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
    }

    /// Ask for the current track's lyrics while a lyrics view is open.
    pub(crate) fn want_lyrics(&mut self) {
        if !(self.immersive || self.route == Route::Lyrics) {
            return;
        }
        let Some(t) = self.pb.track.clone() else { return };
        if t.uri != self.lyrics_req {
            self.lyrics_req = t.uri.clone();
            self.lyrics = None;
            self.lyrics_line = None;
            self.be.send(Cmd::Lyrics(t));
        }
    }

    /// Lines of the current song's lyrics, following playback. Drawn into a scroll area.
    pub(crate) fn lyrics_lines(&mut self, ui: &mut Ui, size: f32, align_center: bool, backdrop: Backdrop) {
        let w = ui.available_width();
        let pad = ui.clip_rect().height() * 0.35;
        let note = |ui: &mut Ui, text: &str| {
            ui.add_space(pad * 0.6);
            let layout = if align_center {
                egui::Layout::top_down(egui::Align::Center)
            } else {
                egui::Layout::top_down(egui::Align::Min)
            };
            ui.with_layout(layout, |ui| ui.label(egui::RichText::new(text).font(heavy(size * 0.8)).color(DIM)));
        };
        let Some(track) = self.pb.track.clone() else {
            return note(ui, "Play something to see its lyrics.");
        };
        let Some(l) = self.lyrics.clone().filter(|l| l.uri == track.uri) else {
            return note(ui, "Looking for lyrics…");
        };
        if !l.found {
            return note(ui, "No lyrics found for this song.");
        }
        if l.instrumental && l.synced.is_empty() {
            return note(ui, "♪  Instrumental");
        }
        ui.add_space(pad);
        let font = heavy(size);
        // Songs mostly in Arabic (or another right-to-left script) align to the right.
        let texts: Vec<&str> = if l.synced.is_empty() {
            l.plain.iter().map(|s| s.as_str()).collect()
        } else {
            l.synced.iter().map(|(_, s)| s.as_str()).collect()
        };
        let words: Vec<&&str> = texts.iter().filter(|t| !t.trim().is_empty()).collect();
        let rtl = !words.is_empty() && words.iter().filter(|t| crate::ui::bidi::is_rtl(t)).count() * 2 > words.len();
        // Lays a line out as rows; returns the rows and the line's bounding rect.
        let place = |ui: &mut Ui, text: &str, col: Color32| -> (Vec<(Pos2, Arc<Galley>)>, Rect) {
            let gs: Vec<Arc<Galley>> = if crate::ui::bidi::has_rtl(text) {
                rtl_rows(ui, text, &font, w, 4)
                    .into_iter()
                    .map(|r| ui.painter().layout_job(crate::ui::bidi::job(&r, font.clone(), col)))
                    .collect()
            } else {
                vec![wrap_galley(ui, text, font.clone(), col, w, 4)]
            };
            let h: f32 = gs.iter().map(|g| g.size().y).sum();
            let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let mut y = r.top();
            let mut bounds = Rect::NOTHING;
            let mut out = Vec::new();
            for g in gs {
                let gw = g.size().x;
                let x = if align_center {
                    r.center().x - gw / 2.0
                } else if rtl {
                    r.right() - gw
                } else {
                    r.left()
                };
                let gr = Rect::from_min_size(pos2(x, y), g.size());
                bounds = bounds.union(gr);
                y += g.size().y;
                out.push((gr.min, g));
            }
            (out, bounds)
        };
        if l.synced.is_empty() {
            for line in &l.plain {
                if line.is_empty() {
                    ui.add_space(size * 0.8);
                    continue;
                }
                let (rows, _) = place(ui, line, TEXT);
                for (p, g) in rows {
                    ui.painter().galley(p, g, TEXT);
                }
                ui.add_space(size * 0.45);
            }
            ui.add_space(20.0);
            ui.label(egui::RichText::new("These lyrics aren't time-synced.").font(body(12.0)).color(DIMMER));
        } else {
            let pos = self.pb.position_now() + 250;
            let cur = l.synced.iter().rposition(|(t, _)| *t <= pos);
            for (i, (t, line)) in l.synced.iter().enumerate() {
                let text = if line.is_empty() { "♪" } else { line.as_str() };
                let past = cur.is_some_and(|c| i < c);
                let now = cur == Some(i);
                // Laid out with the placeholder colour so the paint colour below applies.
                let (rows, r) = place(ui, text, Color32::PLACEHOLDER);
                let resp = ui
                    .interact(r.expand(4.0), Id::unique(("lyric", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let keep = if now {
                    1.0
                } else if resp.hovered() {
                    200.0 / 255.0
                } else if past {
                    95.0 / 255.0
                } else {
                    60.0 / 255.0
                };
                // Dim lines are solid colours mixed with what's behind them: see-through glyphs
                // would darken wherever joined letters overlap.
                let col = if now { TEXT } else { lerp_color(backdrop.at(r.center()), Color32::WHITE, keep) };
                for (p, g) in rows {
                    ui.painter().galley(p, g, col);
                }
                if resp.clicked() {
                    self.acts.push(Act::Cmd(Cmd::Seek(*t)));
                }
                if now && self.lyrics_line != Some(i) {
                    self.lyrics_line = Some(i);
                    ui.scroll_to_rect(r, Some(egui::Align::Center));
                }
                ui.add_space(size * 0.5);
            }
        }
        ui.add_space(pad);
        let layout = egui::Layout::top_down(if align_center {
            egui::Align::Center
        } else if rtl {
            egui::Align::Max
        } else {
            egui::Align::Min
        });
        ui.with_layout(layout, |ui| ui.label(egui::RichText::new("Lyrics from LRCLIB").font(body(11.5)).color(DIMMER)));
        ui.add_space(24.0);
    }

    pub(crate) fn page_lyrics(&mut self, ui: &mut Ui) {
        if let Some(t) = self.pb.track.clone() {
            ui.add_space(6.0);
            overline(ui, ui.cursor().min, "LYRICS");
            ui.add_space(22.0);
            let g =
                line_galley(ui, &format!("{}  ·  {}", t.name, t.artist_line()), semi(15.0), DIM, ui.available_width());
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, DIM);
        }
        self.lyrics_lines(ui, 30.0, false, Backdrop::Flat(BG));
    }

    /// The palette on screen right now (mid-crossfade counts as the newer one once past half).
    pub(crate) fn current_palette(&self, now: f64) -> Palette {
        match &self.palette {
            Some((_, p)) if now - self.palette_at > 0.8 => *p,
            _ => self.palette_prev,
        }
    }

    /// A cover's colours, worked out once its small copy has loaded.
    pub(crate) fn palette_for(&mut self, ctx: &egui::Context, url: &str) -> Option<Palette> {
        if let Some(p) = self.palettes.get(url) {
            return Some(*p);
        }
        if let Ok(egui::load::ImagePoll::Ready { image }) =
            ctx.try_load_image(&crate::art::art_uri(url, 48.0), egui::SizeHint::default())
        {
            let p = palette_of(&image);
            self.palettes.insert(url.to_owned(), p);
            return Some(p);
        }
        None
    }

    /// Full-screen now playing: cover, controls and lyrics over a drifting gradient of the art's colours.
    pub(crate) fn immersive_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_pressed()) || self.pointer_at == 0.0 {
            self.pointer_at = now;
        }
        // (Previews keep the controls up so they show in screenshots.)
        let idle = now - self.pointer_at > 2.5 && std::env::var("RESONA_PREVIEW").is_err();
        // In a window, the top strip moves it (buttons drawn later take their clicks).
        if !self.fullscreen {
            let strip = Rect::from_min_max(full.min, pos2(full.right(), full.top() + 84.0));
            let drag = ui.interact(strip, Id::unique("fs-drag"), Sense::click_and_drag());
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        let chrome = if idle { 0.0 } else { 1.0 };
        if idle {
            ctx.set_cursor_icon(CursorIcon::None);
        } else {
            ctx.request_repaint_after(Duration::from_millis(2600));
        }
        if self.pb.playing {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        let track = self.pb.track.clone();
        let p = ui.painter().clone();
        // A slow-moving gradient made from the cover's colours.
        if let Some(url) = track.as_ref().and_then(|t| t.image(64)) {
            if self.palette.as_ref().is_none_or(|(u, _)| *u != url) {
                if let Ok(egui::load::ImagePoll::Ready { image }) =
                    ctx.try_load_image(&crate::art::art_uri(&url, 48.0), egui::SizeHint::default())
                {
                    self.palette_prev = self.current_palette(now);
                    self.palette_at = now;
                    self.palette = Some((url, palette_of(&image)));
                }
            }
        }
        let field = Field {
            from: self.palette_prev,
            to: self.palette.as_ref().map(|p| p.1).unwrap_or(DEFAULT_PALETTE),
            mix: (((now - self.palette_at) / 1.6).clamp(0.0, 1.0)) as f32,
            t: now as f32,
            full,
            gain: 1.0,
        };
        if field.mix < 1.0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        field.paint(&p);
        let backdrop = Backdrop::Field(field);

        let lyrics_on = self.immersive_lyrics && track.is_some();
        let (left, right) = if lyrics_on {
            let split = full.left() + full.width() * 0.46;
            (
                Rect::from_min_max(full.min, pos2(split, full.bottom())),
                Some(Rect::from_min_max(
                    pos2(split + 20.0, full.top() + 90.0),
                    pos2(full.right() - 90.0, full.bottom() - 70.0),
                )),
            )
        } else {
            (full, None)
        };

        // Playing from.
        if let Some(k) = self.pb.context.clone() {
            let title = self.context_title(&k);
            if !title.is_empty() {
                let g = spaced(ui, "PLAYING FROM", semi(11.0), Color32::from_white_alpha(150), 1.8);
                p.galley(full.min + vec2(48.0, 40.0), g, Color32::WHITE);
                p.text(full.min + vec2(48.0, 58.0), Align2::LEFT_TOP, title, semi(15.0), TEXT);
            }
        }

        // Cover, title, progress, controls; centred in the left part.
        let cw = (left.width() * 0.62).min(full.height() * 0.48).min(560.0).max(160.0);
        let block_h = cw + 230.0;
        let cx = left.center().x;
        let top = full.center().y - block_h / 2.0;
        let cover = Rect::from_min_size(pos2(cx - cw / 2.0, top), vec2(cw, cw));
        p.add(
            egui::epaint::Shadow { offset: [0, 18], blur: 60, spread: 0, color: Color32::from_black_alpha(140) }
                .as_shape(cover, 12),
        );
        art(ui, cover, track.as_ref().and_then(|t| t.image(640)).as_deref(), 12, ic::NOTE);
        let mut y = cover.bottom() + 30.0;
        let maxw = (cw + 120.0).min(left.width() - 60.0);
        match &track {
            Some(t) => {
                let g = line_galley(ui, &t.name, heavy(30.0), TEXT, maxw);
                p.galley(pos2(cx - g.size().x / 2.0, y), g.clone(), TEXT);
                y += g.size().y + 4.0;
                let g = line_galley(ui, &t.artist_line(), semi(17.0), Color32::from_white_alpha(190), maxw);
                p.galley(pos2(cx - g.size().x / 2.0, y), g.clone(), TEXT);
                y += g.size().y + 24.0;
            }
            None => {
                p.text(pos2(cx, y), Align2::CENTER_TOP, "Nothing playing", heavy(28.0), TEXT);
                y += 64.0;
            }
        }
        let dur = track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        let frac = if dur > 0 { self.pb.position_now() as f32 / dur as f32 } else { 0.0 };
        let shown = self.seek_drag.unwrap_or(frac);
        let bar = Rect::from_min_max(pos2(cover.left(), y - 8.0), pos2(cover.right(), y + 8.0));
        let (sresp, sf) = slider(ui, bar, shown, Id::unique("fs-seek"), false);
        if dur > 0 {
            if let Some(f) = sf {
                self.seek_drag = Some(f);
            }
            if sresp.drag_stopped() || sresp.clicked() {
                if let Some(f) = self.seek_drag.take().or(sf) {
                    self.acts.push(Act::Cmd(Cmd::Seek((f * dur as f32) as u64)));
                }
            }
        }
        let tcol = Color32::from_white_alpha(160);
        p.text(
            pos2(cover.left(), y + 14.0),
            Align2::LEFT_TOP,
            model::fmt_ms((shown * dur as f32) as u64),
            semi(11.5),
            tcol,
        );
        p.text(pos2(cover.right(), y + 14.0), Align2::RIGHT_TOP, model::fmt_ms(dur), semi(11.5), tcol);
        y += 66.0;

        let ctl = |ui: &mut Ui, x: f32, glyph: &str, on: Option<bool>, tip: &str, id: &str| -> Response {
            let r = Rect::from_center_size(pos2(x, y), vec2(40.0, 40.0));
            let resp = ui
                .interact(r, Id::unique(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            let lit = on.unwrap_or(true) || resp.hovered();
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                glyph,
                icon(17.0),
                if lit { TEXT } else { Color32::from_white_alpha(120) },
            );
            if on == Some(true) {
                ui.painter().circle_filled(pos2(x, y + 17.0), 2.0, ACCENT_HOT);
            }
            resp
        };
        if ctl(ui, cx - 130.0, ic::SHUFFLE, Some(self.pb.shuffle), "Shuffle", "fs-shuffle").clicked() {
            self.acts.push(Act::Cmd(Cmd::Shuffle(!self.pb.shuffle)));
        }
        if ctl(ui, cx - 66.0, ic::PREV, None, "Previous", "fs-prev").clicked() {
            self.acts.push(Act::Cmd(Cmd::Prev));
        }
        let pr = Rect::from_center_size(pos2(cx, y), vec2(62.0, 62.0));
        let presp = ui.interact(pr, Id::unique("fs-play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.circle_filled(pr.center(), if presp.hovered() { 32.0 } else { 31.0 }, Color32::WHITE);
        play_glyph(&p, pr.center(), 15.0, self.pb.playing, BG);
        if presp.clicked() {
            self.acts.push(Act::Cmd(Cmd::TogglePause));
        }
        if ctl(ui, cx + 66.0, ic::NEXT, None, "Next", "fs-next").clicked() {
            self.acts.push(Act::Cmd(Cmd::Next));
        }
        let (rg, rtip, next_r) = match self.pb.repeat {
            Repeat::Off => (ic::REPEAT_ALL, "Enable repeat", Repeat::All),
            Repeat::All => (ic::REPEAT_ALL, "Enable repeat one", Repeat::One),
            Repeat::One => (ic::REPEAT_ONE, "Disable repeat", Repeat::Off),
        };
        if ctl(ui, cx + 130.0, rg, Some(self.pb.repeat != Repeat::Off), rtip, "fs-repeat").clicked() {
            self.acts.push(Act::Cmd(Cmd::Repeat(next_r)));
        }

        // Lyrics column.
        if let Some(r) = right {
            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("fs-lyrics")
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| self.lyrics_lines(ui, 34.0, false, backdrop));
            });
        }

        // Corner buttons, hidden while the pointer rests.
        if chrome > 0.0 {
            let cy = full.top() + 40.0;
            let mut x = full.right() - 40.0;
            if !self.fullscreen {
                window_buttons(ui, full.right() - 14.0, cy, Color32::from_white_alpha(36));
                x = full.right() - 14.0 - 3.0 * 42.0 - 34.0;
            }
            let btn = |ui: &mut Ui, x: f32, glyph: &str, on: bool, tip: &str, id: &str| -> Response {
                let r = Rect::from_center_size(pos2(x, cy), vec2(40.0, 40.0));
                let resp = ui
                    .interact(r, Id::unique(id), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip);
                ui.painter().rect_filled(
                    r,
                    20,
                    if resp.hovered() { Color32::from_white_alpha(40) } else { Color32::from_white_alpha(16) },
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    icon(14.0),
                    if on { ACCENT_HOT } else { TEXT },
                );
                resp
            };
            if btn(ui, x, ic::DOWN, false, "Close now playing (Esc)", "fs-close").clicked() {
                self.acts.push(Act::Immersive(false));
            }
            let (g, tip) = if self.fullscreen {
                (ic::EXIT_FULLSCREEN, "Exit full screen (F11)")
            } else {
                (ic::FULLSCREEN, "Full screen (F11)")
            };
            if btn(ui, x - 50.0, g, false, tip, "fs-full").clicked() {
                self.acts.push(Act::Fullscreen(!self.fullscreen));
            }
            let tip = if self.immersive_lyrics { "Hide lyrics" } else { "Show lyrics" };
            if btn(ui, x - 100.0, ic::LYRICS, self.immersive_lyrics, tip, "fs-lyrics").clicked() {
                self.immersive_lyrics = !self.immersive_lyrics;
                self.lyrics_line = None;
            }
        }
    }
}

/// What lies behind lyrics, so a dim line can be painted as a solid mix with it.
#[derive(Clone, Copy)]
pub(crate) enum Backdrop {
    Flat(Color32),
    Field(Field),
}

impl Backdrop {
    pub(crate) fn at(&self, p: Pos2) -> Color32 {
        match self {
            Backdrop::Flat(c) => *c,
            Backdrop::Field(f) => f.at(p),
        }
    }
}

pub(crate) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Four colours from a cover, most prominent first (0..1 sRGB).
pub(crate) type Palette = [[f32; 3]; 4];

pub(crate) const DEFAULT_PALETTE: Palette =
    [[0.37, 0.42, 0.96], [0.22, 0.16, 0.45], [0.55, 0.36, 0.80], [0.10, 0.10, 0.22]];

/// Picks a cover's main colours with a small k-means, favouring colourful clusters.
pub(crate) fn palette_of(img: &egui::ColorImage) -> Palette {
    let px: Vec<[f32; 3]> = img
        .pixels()
        .iter()
        .filter(|c| c.a() > 128)
        .map(|c| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0])
        .collect();
    if px.is_empty() {
        return DEFAULT_PALETTE;
    }
    let d2 = |a: &[f32; 3], b: &[f32; 3]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
    // Start from spread-out pixels: the mean, then each time the pixel farthest from all picks.
    let n = px.len() as f32;
    let mean = px.iter().fold([0.0; 3], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n, m[2] + p[2] / n]);
    let mut cs = vec![mean];
    while cs.len() < 6 {
        let far = px.iter().max_by(|a, b| {
            let da = cs.iter().map(|c| d2(a, c)).fold(f32::MAX, f32::min);
            let db = cs.iter().map(|c| d2(b, c)).fold(f32::MAX, f32::min);
            da.total_cmp(&db)
        });
        cs.push(*far.unwrap());
    }
    let mut counts = vec![0usize; cs.len()];
    for _ in 0..10 {
        let mut sums = vec![[0.0f32; 3]; cs.len()];
        counts = vec![0; cs.len()];
        for p in &px {
            let k = (0..cs.len()).min_by(|&i, &j| d2(p, &cs[i]).total_cmp(&d2(p, &cs[j]))).unwrap();
            counts[k] += 1;
            for c in 0..3 {
                sums[k][c] += p[c];
            }
        }
        for k in 0..cs.len() {
            if counts[k] > 0 {
                let m = counts[k] as f32;
                cs[k] = [sums[k][0] / m, sums[k][1] / m, sums[k][2] / m];
            }
        }
    }
    let sat = |c: &[f32; 3]| {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        if hi <= 0.0 { 0.0 } else { (hi - lo) / hi }
    };
    let mut order: Vec<usize> = (0..cs.len()).filter(|&k| counts[k] > 0).collect();
    order.sort_by(|&a, &b| {
        let score = |k: usize| (counts[k] as f32 / n).sqrt() * (0.15 + 1.5 * sat(&cs[k]));
        score(b).total_cmp(&score(a))
    });
    let mut out = DEFAULT_PALETTE;
    for (i, slot) in out.iter_mut().enumerate() {
        let c = cs[order[i % order.len()]];
        // Lift dull colours a little so the wash isn't muddy.
        let s = sat(&c);
        let grey = (c[0] + c[1] + c[2]) / 3.0;
        let boost = if s < 0.08 {
            1.0
        } else if s < 0.6 {
            1.45
        } else {
            1.1
        };
        let c = [0, 1, 2].map(|j| (grey + (c[j] - grey) * boost).clamp(0.0, 1.0));
        // Cap brightness (keeping the hue) so white covers don't wash out the lyrics.
        let hi = c[0].max(c[1]).max(c[2]);
        let k = if hi > 0.6 { 0.6 / hi } else { 1.0 };
        *slot = c.map(|v| v * k);
    }
    out
}

/// The now-playing background: soft blobs of the cover's colours drifting slowly, darkened so
/// white text reads on it. Colours come from one function, so text can be mixed with them.
#[derive(Clone, Copy)]
pub(crate) struct Field {
    pub(crate) from: Palette,
    pub(crate) to: Palette,
    /// Crossfade from `from` to `to`, 0..1.
    pub(crate) mix: f32,
    pub(crate) t: f32,
    pub(crate) full: Rect,
    /// Brightness: 1.0 is the dark full-screen wash, more is livelier.
    pub(crate) gain: f32,
}

impl Field {
    pub(crate) fn sample(pal: &Palette, x: f32, y: f32, aspect: f32, t: f32) -> [f32; 3] {
        // Each blob wanders on its own slow loop.
        const PATHS: [(f32, f32, f32, f32); 4] =
            [(0.13, 0.10, 0.0, 1.3), (0.11, 0.15, 2.1, 0.4), (0.09, 0.12, 4.2, 3.3), (0.15, 0.08, 5.4, 2.2)];
        // Blobs glow over a dark tint of the cover; where none reach, the tint shows.
        let base = pal[0].map(|v| v * 0.12);
        let mut acc = [0.0f32; 3];
        let mut wsum = 0.0;
        for (i, (sx, sy, px, py)) in PATHS.iter().enumerate() {
            let cx = 0.5 + 0.45 * (t * sx + px).sin();
            let cy = 0.5 + 0.45 * (t * sy + py).cos();
            let r = if i == 0 { 0.50 } else { 0.40 };
            let d = ((x - cx) * aspect).powi(2) + (y - cy).powi(2);
            let w = (-d / (r * r)).exp();
            for c in 0..3 {
                acc[c] += pal[i][c] * w;
            }
            wsum += w;
        }
        let cover = wsum.min(1.0);
        let norm = wsum.max(1.0);
        // Darken towards the edges and overall so white text stays readable.
        let v = 1.0 - 0.5 * ((x - 0.5).powi(2) + (y - 0.5).powi(2)) * 2.0;
        [0, 1, 2].map(|c| (base[c] * (1.0 - cover) + acc[c] / norm * 0.55) * v)
    }

    pub(crate) fn at(&self, p: Pos2) -> Color32 {
        let x = (p.x - self.full.left()) / self.full.width().max(1.0);
        let y = (p.y - self.full.top()) / self.full.height().max(1.0);
        let aspect = self.full.width() / self.full.height().max(1.0);
        let t = self.t;
        let a = Self::sample(&self.from, x, y, aspect, t);
        let b = Self::sample(&self.to, x, y, aspect, t);
        let m = self.mix * self.mix * (3.0 - 2.0 * self.mix);
        let c = [0, 1, 2]
            .map(|i| ((a[i] + (b[i] - a[i]) * m) * self.gain).clamp(0.0, 1.0) * 255.0)
            .map(|v| v.round() as u8);
        Color32::from_rgb(c[0], c[1], c[2])
    }

    /// Paints the field as a vertex-coloured grid: smooth at any size, cheap to redraw.
    pub(crate) fn paint(&self, p: &egui::Painter) {
        let (nx, ny) = (36u32, 24u32);
        let mut mesh = egui::Mesh::default();
        for j in 0..=ny {
            for i in 0..=nx {
                let pt = pos2(
                    self.full.left() + self.full.width() * i as f32 / nx as f32,
                    self.full.top() + self.full.height() * j as f32 / ny as f32,
                );
                mesh.colored_vertex(pt, self.at(pt));
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                let a = j * (nx + 1) + i;
                mesh.add_triangle(a, a + 1, a + nx + 2);
                mesh.add_triangle(a, a + nx + 2, a + nx + 1);
            }
        }
        p.add(mesh);
    }
}
