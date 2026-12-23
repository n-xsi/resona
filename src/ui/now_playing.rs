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
            self.be.send(Cmd::Lyrics(t));
        }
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
            ui.add_space(6.0);
        }
        // The rest of the page, exactly: the sheet scrolls itself.
        let h = (ui.clip_rect().bottom() - ui.cursor().top() - 60.0).max(240.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        self.lyrics_sheet(ui, r, 30.0, Backdrop::Flat(BG), true);
        self.lyrics_credit(ui, pos2(r.left(), r.bottom() + 8.0));
    }

    /// The palette on screen right now (mid-crossfade counts as the newer one once past half).
    pub(crate) fn current_palette(&self, now: f64) -> Palette {
        match &self.palette {
            Some((_, p)) if now - self.palette_at > 0.8 => *p,
            _ => self.palette_prev,
        }
    }

    /// Full-screen now playing: cover, controls and lyrics over a drifting gradient of the art's
    /// colours. With the pointer at rest, or outside the window, only the song and lyrics stay.
    pub(crate) fn immersive_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.rest.update(&ctx, now, self.pb.volume);
        let live = !self.rest.asleep;
        // 0 with the controls up, 1 with them gone.
        let rest = self.rest.away.x;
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

        // The transport needs its room: narrow windows give it more of the width, and the narrowest
        // all of it (the Lyrics page still has them).
        let narrow = self.fit == Fit::Bar;
        let lyrics_on = self.immersive_lyrics && track.is_some() && full.width() >= 600.0;
        let (left, right) = if lyrics_on {
            let split = full.left() + full.width() * if narrow { 0.54 } else { 0.46 };
            (
                Rect::from_min_max(full.min, pos2(split, full.bottom())),
                Some(Rect::from_min_max(
                    pos2(split + 20.0, full.top() + 56.0),
                    pos2(full.right() - if narrow { 24.0 } else { 80.0 }, full.bottom() - 64.0),
                )),
            )
        } else {
            (full, None)
        };

        // Cover, title, progress, controls; centred in the left part. Without the controls the
        // cover grows into their place.
        let size =
            |share: f32, high: f32, most: f32| (left.width() * share).min(full.height() * high).min(most).max(160.0);
        let cw = egui::lerp(size(0.62, 0.46, 520.0)..=size(0.70, 0.56, 560.0), rest);
        let block_h = cw + egui::lerp(230.0..=104.0, rest);
        let cx = left.center().x;
        let top = full.center().y - block_h / 2.0;
        let cover = Rect::from_min_size(pos2(cx - cw / 2.0, top), vec2(cw, cw));
        p.add(
            egui::epaint::Shadow { offset: [0, 18], blur: 60, spread: 0, color: Color32::from_black_alpha(140) }
                .as_shape(cover, 12),
        );
        let px = (560.0 * ctx.pixels_per_point()) as u32;
        art_for(ui, cover, track.as_ref().and_then(|t| t.image(px)).as_deref(), 12, ic::NOTE, 560.0);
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

        if let Some(r) = right {
            // Larger in larger windows, in even steps so letters aren't redrawn while resizing.
            let size = (full.height() * 0.046).min(r.width() * 0.085).clamp(24.0, 54.0);
            let size = (size / 2.0).round() * 2.0;
            self.lyrics_sheet(ui, r, size, backdrop, live);
            let held = self.lyrics_credit(ui, pos2(r.left(), full.bottom() - 46.0));
            self.rest.held |= held;
        }

        // Everything below fades and sinks away at rest.
        if rest < 0.99 {
            let sink = 24.0 * rest;
            ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| {
                if !live {
                    ui.disable();
                }
                ui.set_opacity(1.0 - smooth(rest));
                self.fs_transport(ui, pos2(cx, y + sink), (cw, left.width()), &track, backdrop);
                self.fs_corners(ui, full.translate(vec2(0.0, sink)), cover, &track);
            });
        }
    }

    /// Progress, then the transport row with the volume button at its end.
    fn fs_transport(
        &mut self,
        ui: &mut Ui,
        at: Pos2,
        (cover_w, room): (f32, f32),
        track: &Option<Track>,
        backdrop: Backdrop,
    ) {
        let cx = at.x;
        // Wide enough for the buttons, however small the cover is.
        let w = cover_w.max(380.0).min(room - 40.0);
        let (l, r) = (cx - w / 2.0, cx + w / 2.0);
        let dur = track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        let frac = if dur > 0 { self.pb.position_now() as f32 / dur as f32 } else { 0.0 };
        let shown = self.seek_drag.unwrap_or(frac);
        let bar = Rect::from_min_max(pos2(l, at.y - 8.0), pos2(r, at.y + 8.0));
        let (sresp, sf) = slider(ui, bar, shown, Id::unique("fs-seek"), false);
        self.rest.held |= sresp.hovered() || sresp.dragged();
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
        let clock = |ui: &Ui, x: f32, a: Align2, ms: u64| {
            ui.painter().text(pos2(x, at.y + 14.0), a, model::fmt_ms(ms), semi(11.5), tcol)
        };
        clock(ui, l, Align2::LEFT_TOP, (shown * dur as f32) as u64);
        let end = clock(ui, r, Align2::RIGHT_TOP, dur);

        let y = at.y + 66.0;
        // The volume button sits under the song's length; the others close up if that's tight.
        let vx = end.center().x;
        let step = ((vx - cx - 46.0) / 130.0).clamp(0.6, 1.0);
        let mut held = false;
        let mut ctl = |ui: &mut Ui, dx: f32, glyph: &str, on: Option<bool>, tip: &str, id: &str| -> bool {
            let c = pos2(cx + dx * step, y);
            let resp = ui
                .interact(Rect::from_center_size(c, vec2(40.0, 40.0)), Id::unique(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            let lit = on.unwrap_or(true) || resp.hovered();
            let col = if lit { TEXT } else { Color32::from_white_alpha(120) };
            ui.painter().text(c, Align2::CENTER_CENTER, glyph, icon(17.0), col);
            if on == Some(true) {
                ui.painter().circle_filled(c + vec2(0.0, 17.0), 2.0, ACCENT_HOT);
            }
            held |= resp.hovered();
            resp.clicked()
        };
        if ctl(ui, -130.0, ic::SHUFFLE, Some(self.pb.shuffle), "Shuffle", "fs-shuffle") {
            self.acts.push(Act::Cmd(Cmd::Shuffle(!self.pb.shuffle)));
        }
        if ctl(ui, -66.0, ic::PREV, None, "Previous", "fs-prev") {
            self.acts.push(Act::Cmd(Cmd::Prev));
        }
        if ctl(ui, 66.0, ic::NEXT, None, "Next", "fs-next") {
            self.acts.push(Act::Cmd(Cmd::Next));
        }
        let (rg, rtip, next_r) = match self.pb.repeat {
            Repeat::Off => (ic::REPEAT_ALL, "Enable repeat", Repeat::All),
            Repeat::All => (ic::REPEAT_ALL, "Enable repeat one", Repeat::One),
            Repeat::One => (ic::REPEAT_ONE, "Disable repeat", Repeat::Off),
        };
        if ctl(ui, 130.0, rg, Some(self.pb.repeat != Repeat::Off), rtip, "fs-repeat") {
            self.acts.push(Act::Cmd(Cmd::Repeat(next_r)));
        }
        let pr = Rect::from_center_size(pos2(cx, y), vec2(62.0, 62.0));
        let presp = ui.interact(pr, Id::unique("fs-play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().circle_filled(pr.center(), if presp.hovered() { 32.0 } else { 31.0 }, Color32::WHITE);
        play_glyph(ui.painter(), pr.center(), 15.0, self.pb.playing, BG);
        if presp.clicked() {
            self.acts.push(Act::Cmd(Cmd::TogglePause));
        }
        self.rest.held |= held || presp.hovered();
        self.rising_volume(ui, pos2(vx, y), backdrop);
    }

    /// A mute button centred on `at`; pointing at it raises a slider above it. The wheel works on
    /// both.
    fn rising_volume(&mut self, ui: &mut Ui, at: Pos2, backdrop: Backdrop) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let btn = Rect::from_center_size(at, vec2(40.0, 40.0));
        let panel = Rect::from_min_max(pos2(at.x - 23.0, btn.top() - 180.0), pos2(at.x + 23.0, btn.top() - 2.0));
        // Once open it stays while the pointer is anywhere around the two.
        let near = if self.rest.volume_open { btn.union(panel).expand(14.0) } else { btn };
        let over = ui.is_enabled() && ctx.pointer_hover_pos().is_some_and(|p| near.contains(p));
        let dragging = ctx.is_being_dragged(Id::unique("fs-vol"));
        self.rest.volume_open = over || dragging || now < self.rest.volume_until;
        self.rest.held |= over || dragging;
        if now < self.rest.volume_until {
            ctx.request_repaint_after(Duration::from_secs_f64(self.rest.volume_until - now));
        }
        let open = ctx.animate_bool_with_time(Id::unique("fs-vol-open"), self.rest.volume_open, 0.16);

        if open > 0.0 {
            let up = smooth(open);
            let opacity = ui.opacity();
            let panel = panel.translate(vec2(0.0, 10.0 * (1.0 - up)));
            let fill = lerp_color(backdrop.at(panel.center()), Color32::BLACK, 0.35);
            let slot = Rect::from_min_max(panel.min + vec2(0.0, 36.0), panel.max - vec2(0.0, 12.0));
            let resp = ui
                .interact(slot.expand2(vec2(0.0, 6.0)), Id::unique("fs-vol"), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.is_pointer_button_down_on() || resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.set_volume((slot.bottom() - p.y) / slot.height());
                }
            }
            ui.set_opacity(opacity * up);
            let v = self.pb.volume.clamp(0.0, 1.0);
            let p = ui.painter();
            p.rect_filled(panel, 12, fill);
            p.rect_stroke(panel, 12, Stroke::new(1.0, Color32::from_white_alpha(34)), egui::StrokeKind::Inside);
            let pct = format!("{}%", (v * 100.0).round());
            p.text(pos2(at.x, panel.top() + 18.0), Align2::CENTER_CENTER, pct, semi(11.5), TEXT);
            let track = Rect::from_center_size(slot.center(), vec2(4.0, slot.height()));
            p.rect_filled(track, 2, Color32::from_white_alpha(60));
            let knob = pos2(at.x, egui::lerp(slot.bottom()..=slot.top(), v));
            p.rect_filled(Rect::from_min_max(pos2(track.left(), knob.y), track.max), 2, Color32::WHITE);
            p.circle_filled(knob, if resp.hovered() || dragging { 7.0 } else { 6.0 }, Color32::WHITE);
            ui.set_opacity(opacity);
        }

        let resp = ui.interact(btn, Id::unique("fs-mute"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let col = if resp.hovered() || self.rest.volume_open { TEXT } else { Color32::from_white_alpha(190) };
        ui.painter().text(at, Align2::CENTER_CENTER, volume_glyph(self.pb.volume), icon(17.0), col);
        if resp.clicked() {
            self.run_action(Action::Mute);
        }
        let wheel = if over { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if wheel != 0.0 {
            self.set_volume(self.pb.volume + wheel / 600.0);
        }
    }

    /// What's playing from where, and the buttons in the top corner.
    fn fs_corners(&mut self, ui: &mut Ui, full: Rect, cover: Rect, track: &Option<Track>) {
        if let Some(k) = self.pb.context.clone().filter(|_| track.is_some()) {
            let title = self.context_title(&k);
            // (In a small window the cover needs the room.)
            let right = full.left() + 60.0 + text_width(ui, &title, semi(15.0)).max(100.0);
            let free = cover.top() > full.top() + 84.0 || cover.left() > right;
            if !title.is_empty() && free {
                let g = spaced(ui, "PLAYING FROM", semi(11.0), Color32::from_white_alpha(150), 1.8);
                ui.painter().galley(full.min + vec2(48.0, 40.0), g, Color32::WHITE);
                ui.painter().text(full.min + vec2(48.0, 58.0), Align2::LEFT_TOP, title, semi(15.0), TEXT);
            }
        }
        let cy = full.top() + 40.0;
        let mut x = full.right() - 40.0;
        if !self.fullscreen {
            window_buttons(ui, full.right() - 14.0, cy, Color32::from_white_alpha(36));
            x = full.right() - 14.0 - 3.0 * 42.0 - 34.0;
        }
        let mut held = false;
        let mut btn = |ui: &mut Ui, x: f32, glyph: &str, on: bool, tip: &str, id: &str| -> bool {
            let r = Rect::from_center_size(pos2(x, cy), vec2(40.0, 40.0));
            let resp = ui
                .interact(r, Id::unique(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            ui.painter().rect_filled(r, 20, Color32::from_white_alpha(if resp.hovered() { 40 } else { 16 }));
            let col = if on { ACCENT_HOT } else { TEXT };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(14.0), col);
            held |= resp.hovered();
            resp.clicked()
        };
        if btn(ui, x, ic::DOWN, false, "Close now playing (Esc)", "fs-close") {
            self.acts.push(Act::Immersive(false));
        }
        let (g, tip) = if self.fullscreen {
            (ic::EXIT_FULLSCREEN, "Exit full screen (F11)")
        } else {
            (ic::FULLSCREEN, "Full screen (F11)")
        };
        if btn(ui, x - 50.0, g, false, tip, "fs-full") {
            self.acts.push(Act::Fullscreen(!self.fullscreen));
        }
        let tip = if self.immersive_lyrics { "Hide lyrics" } else { "Show lyrics" };
        if btn(ui, x - 100.0, ic::LYRICS, self.immersive_lyrics, tip, "fs-lyrics") {
            self.immersive_lyrics = !self.immersive_lyrics;
        }
        // While another device has the music: which one, as a button that brings it here.
        if let Some(name) = self.other_device() {
            let g = line_galley(ui, &name, semi(13.0), TEXT, 200.0);
            let right = x - 130.0;
            let r = Rect::from_min_max(pos2(right - g.size().x - 58.0, cy - 20.0), pos2(right, cy + 20.0));
            let resp = ui
                .interact(r, Id::unique("fs-device"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("Playing on {name}. Click to play on this PC."));
            ui.painter().rect_filled(r, 20, Color32::from_white_alpha(if resp.hovered() { 40 } else { 16 }));
            let kind = self.pb.remote.as_ref().map_or("", |d| d.kind.as_str());
            paint_device(ui.painter(), pos2(r.left() + 26.0, cy), 15.0, kind, ACCENT_HOT);
            ui.painter().galley(pos2(r.left() + 42.0, cy - g.size().y / 2.0), g, TEXT);
            held |= resp.hovered();
            if resp.clicked() {
                self.acts.push(Act::Cmd(Cmd::PlayHere));
            }
        }
        self.rest.held |= held;
    }
}

/// When the full-screen controls are up. They leave once the pointer has been still for a second
/// (leaving the window counts as still), and come back when it moves.
#[derive(Default)]
pub(crate) struct Rest {
    pub(crate) asleep: bool,
    /// 0 with the controls up, 1 with them gone.
    pub(crate) away: Spring,
    /// The pointer is on a control, or drags one: they stay. Set while drawing, for the next frame.
    pub(crate) held: bool,
    /// When the pointer last moved, and where it stopped.
    moved_at: f64,
    stopped: Option<Pos2>,
    drawn_at: f64,
    volume: Option<f32>,
    volume_open: bool,
    /// The volume panel shows itself until then, after a change by keyboard.
    volume_until: f64,
}

impl Rest {
    const AFTER: f64 = 1.0;

    fn update(&mut self, ctx: &egui::Context, now: f64, volume: f32) {
        // Opened just now, or again after a while: start with the controls up.
        let opened = self.volume.is_none() || now - self.drawn_at > 1.0;
        let dt = (now - self.drawn_at) as f32;
        self.drawn_at = now;
        let (pos, moved, down) =
            ctx.input(|i| (i.pointer.hover_pos(), i.pointer.delta() != Vec2::ZERO, i.pointer.any_down()));
        let woken = if self.asleep {
            // Not by a nudge of the table.
            down || match (self.stopped, pos) {
                (Some(a), Some(b)) => a.distance(b) >= 3.0,
                (None, p) => p.is_some(),
                _ => false,
            }
        } else {
            moved || down || std::mem::take(&mut self.held)
        };
        // A volume change (by shortcut, say) brings the controls up too, to show the new level.
        let louder = self.volume.is_some_and(|v| v != volume);
        self.volume = Some(volume);
        if louder && !opened {
            self.volume_until = now + 1.2;
        }
        if opened || woken || louder {
            self.moved_at = now;
        }
        // (Previews keep the controls up so they show in screenshots, unless asked not to.)
        let stay = std::env::var("RESONA_PREVIEW").is_ok() && std::env::var("RESONA_PREVIEW_IDLE").is_err();
        let asleep = !stay && now - self.moved_at > Self::AFTER;
        if asleep && !self.asleep {
            self.stopped = pos;
        }
        self.asleep = asleep;
        if opened {
            self.away = Spring::at(asleep as u8 as f32);
        }
        if self.away.pull(asleep as u8 as f32, 260.0, 32.0, dt.clamp(0.0, 0.1)) {
            ctx.request_repaint();
        }
        if asleep {
            ctx.set_cursor_icon(CursorIcon::None);
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64((Self::AFTER + 0.02 - (now - self.moved_at)).max(0.02)));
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
