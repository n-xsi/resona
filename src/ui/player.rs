//! The player card on the right: artwork, controls, volume and the up-next queue.

use crate::ui::*;

impl App {
    pub(crate) fn player_panel(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let track = self.pb.track.clone();
        let enabled = track.is_some();
        let card_h = (full.height() - 150.0).clamp(440.0, 560.0).min(full.height());
        let card = Rect::from_min_size(full.min, vec2(full.width(), card_h));
        ui.painter().rect_filled(card, R_PANEL, PANEL);

        // Header: title, heart, up-next toggle.
        let hy = card.top() + 26.0;
        ui.painter().text(pos2(card.left() + 20.0, hy), Align2::LEFT_CENTER, "Player", semi(15.0), TEXT);
        let qr = Rect::from_center_size(pos2(card.right() - 26.0, hy), vec2(30.0, 30.0));
        let qresp = ui
            .interact(qr, Id::unique("queue-btn"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if self.show_queue { "Hide up next" } else { "Show up next" });
        let qcol = if self.show_queue {
            ACCENT_HOT
        } else if qresp.hovered() {
            TEXT
        } else {
            DIM
        };
        ui.painter().text(qr.center(), Align2::CENTER_CENTER, ic::QUEUE, icon(15.0), qcol);
        if qresp.clicked() {
            self.show_queue = !self.show_queue;
        }
        let hbtn = |ui: &mut Ui, x: f32, glyph: &str, on: bool, tip: &str, id: &str| -> Response {
            let r = Rect::from_center_size(pos2(x, hy), vec2(30.0, 30.0));
            let resp = ui
                .interact(r, Id::unique(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            let col = if on {
                ACCENT_HOT
            } else if resp.hovered() {
                TEXT
            } else {
                DIM
            };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(15.0), col);
            resp
        };
        let on_lyrics = self.route == Route::Lyrics;
        if hbtn(
            ui,
            card.right() - 94.0,
            ic::LYRICS,
            on_lyrics,
            if on_lyrics { "Close lyrics" } else { "Lyrics" },
            "np-lyrics",
        )
        .clicked()
        {
            self.acts.push(if on_lyrics { Act::Back } else { Act::Go(Route::Lyrics) });
        }
        if hbtn(ui, card.right() - 128.0, ic::FULLSCREEN, false, "Now playing view", "np-full").clicked() {
            self.acts.push(Act::Immersive(true));
        }
        if let Some(t) = track.as_ref().filter(|t| !t.id.is_empty()) {
            let saved = self.saved.get(&t.id).copied().unwrap_or(false);
            let hr = Rect::from_center_size(pos2(card.right() - 60.0, hy), vec2(30.0, 30.0));
            let resp = ui
                .interact(hr, Id::unique("np-heart"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if saved { "Remove from Liked Songs" } else { "Save to Liked Songs" });
            let col = if saved {
                ACCENT_HOT
            } else if resp.hovered() {
                TEXT
            } else {
                DIM
            };
            ui.painter().text(
                hr.center(),
                Align2::CENTER_CENTER,
                if saved { ic::HEART_FILL } else { ic::HEART },
                icon(15.0),
                col,
            );
            if resp.clicked() {
                self.acts.push(Act::Cmd(Cmd::SetSaved(t.id.clone(), !saved)));
            }
        }

        let block_h = 128.0;
        let block = Rect::from_min_max(pos2(card.left(), card.bottom() - block_h), card.max);
        let progress_y = block.top() - 30.0;

        // Cover. Below it: title (~27), artists (21), album (~16) and a gap above the slider.
        let room = progress_y - 108.0 - (hy + 26.0);
        let size = (card.width() - 100.0).min(room).max(72.0);
        let ar = Rect::from_min_size(pos2(card.center().x - size / 2.0, hy + 26.0), vec2(size, size));
        let px = (size * ui.ctx().pixels_per_point()) as u32;
        art(ui, ar, track.as_ref().and_then(|t| t.image(px)).as_deref(), R_CARD, ic::NOTE);

        // Title, artists, album.
        let cx = card.center().x;
        let maxw = card.width() - 40.0;
        let mut y = ar.bottom() + 18.0;
        match &track {
            Some(t) => {
                let g = line_galley(ui, &t.name, heavy(21.0), TEXT, maxw);
                let gr = Rect::from_min_size(pos2(cx - g.size().x / 2.0, y), g.size());
                let r =
                    ui.interact(gr, Id::unique("np-title"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().galley(gr.min, g, TEXT);
                if r.clicked() {
                    if let Some(al) = t.album.as_ref().filter(|a| !a.id.is_empty()) {
                        self.acts.push(Act::Go(Route::Album(al.id.clone())));
                    }
                }
                y += gr.height() + 2.0;
                let aw = text_width(ui, &t.artist_line(), semi(14.0)).min(maxw);
                self.artist_links(
                    ui,
                    &t.artists,
                    pos2(cx - aw / 2.0, y),
                    maxw,
                    semi(14.0),
                    DIM,
                    false,
                    Id::unique("np-artists"),
                );
                y += 21.0;
                // Skipped when the window is too short for it to clear the progress bar.
                if let Some(al) = t.album.as_ref().filter(|_| y + 16.0 <= progress_y - 12.0) {
                    let g = line_galley(ui, &al.name, body(12.0), DIMMER, maxw);
                    ui.painter().galley(pos2(cx - g.size().x / 2.0, y), g, DIMMER);
                }
            }
            None => {
                ui.painter().text(pos2(cx, y), Align2::CENTER_TOP, "Nothing playing", heavy(20.0), TEXT);
                y += 32.0;
                let g = wrap_galley(ui, idle_message(&self.engine.state), body(12.5), DIM, maxw, 3);
                let gw = g.size().x;
                ui.painter().galley(pos2(cx - gw / 2.0, y), g, DIM);
            }
        }

        // Progress.
        let dur = track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        let pos = self.pb.position_now();
        let bar =
            Rect::from_min_max(pos2(card.left() + 62.0, progress_y - 8.0), pos2(card.right() - 62.0, progress_y + 8.0));
        let shown = self.seek_slider(ui, bar, pos, dur);
        let shown_ms = (shown * dur as f32) as u64;
        ui.painter().text(
            pos2(card.left() + 20.0, progress_y),
            Align2::LEFT_CENTER,
            model::fmt_ms(shown_ms),
            semi(11.5),
            DIM,
        );
        ui.painter().text(
            pos2(card.right() - 20.0, progress_y),
            Align2::RIGHT_CENTER,
            model::fmt_ms(dur),
            semi(11.5),
            DIM,
        );
        if self.pb.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }

        // Accent block with the transport controls and volume.
        ui.painter().rect_filled(block, CornerRadius { nw: 0, ne: 0, sw: R_PANEL, se: R_PANEL }, ACCENT);
        let row_y = block.top() + 46.0;
        let ctl = |ui: &mut Ui, x: f32, glyph: &str, active: Option<bool>, tip: &str, id: &str| -> Response {
            let r = Rect::from_center_size(pos2(x, row_y), vec2(34.0, 34.0));
            let resp = ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = active.unwrap_or(true);
            let col = if !enabled {
                Color32::from_white_alpha(110)
            } else if on || resp.hovered() {
                ON_ACCENT
            } else {
                Color32::from_white_alpha(150)
            };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(15.0), col);
            if active == Some(true) {
                ui.painter().circle_filled(pos2(x, row_y + 14.0), 2.0, ON_ACCENT);
            }
            resp.on_hover_text(tip)
        };
        let (rg, rtip, next_r) = match self.pb.repeat {
            Repeat::Off => (ic::REPEAT_ALL, "Enable repeat", Repeat::All),
            Repeat::All => (ic::REPEAT_ALL, "Enable repeat one", Repeat::One),
            Repeat::One => (ic::REPEAT_ONE, "Disable repeat", Repeat::Off),
        };
        if ctl(ui, cx - 112.0, rg, Some(self.pb.repeat != Repeat::Off), rtip, "c-repeat").clicked() {
            self.acts.push(Act::Cmd(Cmd::Repeat(next_r)));
        }
        if ctl(ui, cx - 58.0, ic::PREV, None, "Previous", "c-prev").clicked() {
            self.acts.push(Act::Cmd(Cmd::Prev));
        }
        let pr = Rect::from_center_size(pos2(cx, row_y), vec2(52.0, 52.0));
        let presp = ui.interact(pr, Id::unique("c-play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let rad = if presp.hovered() { 27.0 } else { 26.0 };
        ui.painter().circle_filled(pr.center(), rad, Color32::WHITE);
        if self.pb.loading && self.pb.playing {
            spinner(ui.painter(), pr.center(), 8.0, ui.ctx().input(|i| i.time), ACCENT);
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        } else {
            play_glyph(ui.painter(), pr.center(), 13.0, self.pb.playing, ACCENT);
        }
        if presp.clicked() {
            self.acts.push(Act::Cmd(Cmd::TogglePause));
        }
        if ctl(ui, cx + 58.0, ic::NEXT, None, "Next", "c-next").clicked() {
            self.acts.push(Act::Cmd(Cmd::Next));
        }
        if ctl(ui, cx + 112.0, ic::SHUFFLE, Some(self.pb.shuffle), "Shuffle", "c-shuffle").clicked() {
            self.acts.push(Act::Cmd(Cmd::Shuffle(!self.pb.shuffle)));
        }

        self.volume_control(ui, pos2(cx - 104.0, block.top() + 102.0), 186.0);

        if self.show_queue {
            let q = Rect::from_min_max(pos2(full.left(), card.bottom() + 18.0), full.max);
            if q.height() > 110.0 {
                self.up_next(ui, q);
            }
        }
    }

    /// The song's progress, `pos` of `dur` ms, as a slider that seeks. Returns the part shown.
    fn seek_slider(&mut self, ui: &mut Ui, rect: Rect, pos: u64, dur: u64) -> f32 {
        let frac = if dur > 0 { pos as f32 / dur as f32 } else { 0.0 };
        let shown = self.seek_drag.unwrap_or(frac);
        let (resp, to) = slider(ui, rect, shown, Id::unique("seek"), false);
        if dur > 0 {
            if let Some(f) = to {
                self.seek_drag = Some(f);
            }
            if resp.drag_stopped() || resp.clicked() {
                if let Some(f) = self.seek_drag.take().or(to) {
                    self.acts.push(Act::Cmd(Cmd::Seek((f * dur as f32) as u64)));
                }
            }
        }
        shown
    }

    /// The player as a bar along the bottom, for windows too narrow for its column: progress along
    /// the top edge, the song (which opens the now-playing view) and the main controls.
    pub(crate) fn player_bar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let track = self.pb.track.clone();
        let dur = track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        let line =
            Rect::from_min_max(pos2(full.left() + 14.0, full.top()), pos2(full.right() - 14.0, full.top() + 14.0));
        self.seek_slider(ui, line, self.pb.position_now(), dur);
        if self.pb.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }

        let cy = full.top() + 43.0;
        let ctl = |ui: &mut Ui, x: f32, glyph: &str, on: bool, tip: &str, id: &str| -> bool {
            let r = Rect::from_center_size(pos2(x, cy), vec2(34.0, 34.0));
            let resp = ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let col = if on {
                ACCENT_HOT
            } else if resp.hovered() {
                TEXT
            } else {
                DIM
            };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(15.0), col);
            resp.on_hover_text(tip).clicked()
        };
        let right = full.right() - 32.0;
        if ctl(ui, right, ic::QUEUE, self.route == Route::Queue, "Queue", "b-queue") {
            self.acts.push(Act::Go(Route::Queue));
        }
        if ctl(ui, right - 54.0, ic::NEXT, false, "Next", "b-next") {
            self.acts.push(Act::Cmd(Cmd::Next));
        }
        if ctl(ui, right - 146.0, ic::PREV, false, "Previous", "b-prev") {
            self.acts.push(Act::Cmd(Cmd::Prev));
        }
        let pr = Rect::from_center_size(pos2(right - 100.0, cy), vec2(40.0, 40.0));
        let play = ui.interact(pr, Id::unique("b-play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().circle_filled(pr.center(), if play.hovered() { 20.5 } else { 20.0 }, ACCENT);
        if self.pb.loading && self.pb.playing {
            spinner(ui.painter(), pr.center(), 7.0, ui.ctx().input(|i| i.time), ON_ACCENT);
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        } else {
            play_glyph(ui.painter(), pr.center(), 10.0, self.pb.playing, ON_ACCENT);
        }
        if play.clicked() {
            self.acts.push(Act::Cmd(Cmd::TogglePause));
        }

        let song = Rect::from_min_max(pos2(full.left() + 14.0, cy - 23.0), pos2(right - 174.0, cy + 23.0));
        let ar = Rect::from_min_size(song.min, vec2(46.0, 46.0));
        let px = (ar.width() * ui.ctx().pixels_per_point()) as u32;
        art(ui, ar, track.as_ref().and_then(|t| t.image(px)).as_deref(), R_ART, ic::NOTE);
        let x = ar.right() + 12.0;
        let (title, by) = match &track {
            Some(t) => (t.name.clone(), t.artist_line()),
            None => ("Nothing playing".into(), idle_message(&self.engine.state).to_owned()),
        };
        let g = line_galley(ui, &title, semi(14.0), TEXT, song.right() - x);
        ui.painter().galley(pos2(x, cy - 19.0), g, TEXT);
        let g = line_galley(ui, &by, body(12.0), DIM, song.right() - x);
        ui.painter().galley(pos2(x, cy + 2.0), g, DIM);
        if track.is_some()
            && ui
                .interact(song, Id::unique("b-song"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Now playing view")
                .clicked()
        {
            self.acts.push(Act::Immersive(true));
        }
    }

    /// Mute button centred on `at`, then a volume slider `w` wide that the wheel moves too. White,
    /// for drawing on the accent colour.
    pub(crate) fn volume_control(&mut self, ui: &mut Ui, at: Pos2, w: f32) {
        let v = self.pb.volume;
        let mr = Rect::from_center_size(at, vec2(28.0, 28.0));
        let mresp = ui.interact(mr, Id::unique("mute"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().text(
            mr.center(),
            Align2::CENTER_CENTER,
            volume_glyph(v),
            icon(14.0),
            if mresp.hovered() { ON_ACCENT } else { Color32::from_white_alpha(190) },
        );
        if mresp.on_hover_text(if v > 0.001 { "Mute" } else { "Unmute" }).clicked() {
            self.run_action(Action::Mute);
        }
        let vr = Rect::from_min_size(pos2(at.x + 22.0, at.y - 8.0), vec2(w, 16.0));
        let (vresp, vf) = slider(ui, vr, v, Id::unique("vol"), true);
        if let Some(f) = vf {
            self.set_volume(f);
        }
        let scroll = if vresp.hovered() { ui.ctx().input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if scroll != 0.0 {
            self.set_volume(self.pb.volume + scroll / 600.0);
        }
    }

    pub(crate) fn set_volume(&mut self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        if (v - self.pb.volume).abs() > 0.002 || (v != self.pb.volume && (v == 0.0 || v == 1.0)) {
            self.pb.volume = v;
            self.acts.push(Act::Cmd(Cmd::Volume(v)));
        }
    }

    pub(crate) fn up_next(&mut self, ui: &mut Ui, rect: Rect) {
        let c = panel_box(ui, rect, "Up next");
        // "Open queue" goes to the full queue page; "Clear" sits to its left.
        let or = Rect::from_min_size(pos2(rect.right() - 70.0, rect.top() + 12.0), vec2(56.0, 26.0));
        let r = ui.interact(or, Id::unique("q-open"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().text(
            or.right_center(),
            Align2::RIGHT_CENTER,
            "Open",
            semi(12.5),
            if r.hovered() { TEXT } else { DIM },
        );
        if r.on_hover_text("Open the queue (Ctrl+Shift+J)").clicked() {
            self.acts.push(Act::Go(Route::Queue));
        }
        if !self.pb.queue.is_empty() {
            let cr = Rect::from_min_size(pos2(rect.right() - 126.0, rect.top() + 12.0), vec2(48.0, 26.0));
            let r = ui.interact(cr, Id::unique("q-clear"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().text(
                cr.right_center(),
                Align2::RIGHT_CENTER,
                "Clear",
                semi(12.5),
                if r.hovered() { TEXT } else { DIM },
            );
            if r.on_hover_text("Clear your queue").clicked() {
                self.acts.push(Act::Cmd(Cmd::ClearQueue));
            }
        }
        let area = Rect::from_min_max(c.min - vec2(10.0, 0.0), c.max + vec2(10.0, 0.0));
        let from = self.pb.context.as_deref().map(|k| self.context_title(k)).unwrap_or_default();
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("queue").auto_shrink([false, false]).show(ui, |ui| {
                let queue = self.pb.queue.clone();
                let upcoming = self.pb.upcoming.clone();
                let autoplay = self.pb.autoplay.clone();
                if queue.is_empty() && upcoming.is_empty() && autoplay.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("Nothing queued. Right-click a song to add it.")
                                .font(body(12.5))
                                .color(DIMMER),
                        );
                    });
                    return;
                }
                if !queue.is_empty() {
                    small_label(ui, "IN YOUR QUEUE");
                    let n = queue.len();
                    let mut rows = Vec::with_capacity(n);
                    let mut started = None;
                    for (i, t) in queue.iter().enumerate() {
                        let r = queue_row_with(ui, t, false, Id::unique(("q", i)), Sense::click_and_drag());
                        if r.drag_started() {
                            started = Some(i);
                        }
                        rows.push(r.rect);
                        // Hover buttons: move to top, remove.
                        if hover_ok(ui) && r.hovered() || r.context_menu_opened() {
                            let x = r.rect.right() - 16.0;
                            if row_icon(ui, pos2(x, r.rect.center().y), ic::CLOSE, Id::unique(("q-x", i)), "Remove")
                                .clicked()
                            {
                                self.acts.push(Act::Cmd(Cmd::Dequeue(i)));
                            }
                            if i > 0
                                && row_icon(
                                    ui,
                                    pos2(x - 28.0, r.rect.center().y),
                                    ic::UP,
                                    Id::unique(("q-up", i)),
                                    "Move to top",
                                )
                                .clicked()
                            {
                                self.acts.push(Act::Cmd(Cmd::QueueTop(i)));
                            }
                        }
                        if r.double_clicked() {
                            self.acts.push(Act::Cmd(Cmd::JumpQueue(i)));
                        }
                        r.context_menu(|ui| {
                            if menu_item(ui, ic::PLAY, "Play now").clicked() {
                                self.acts.push(Act::Cmd(Cmd::JumpQueue(i)));
                                ui.close();
                            }
                            if i > 0 && menu_item(ui, ic::UP, "Move to top").clicked() {
                                self.acts.push(Act::Cmd(Cmd::QueueTop(i)));
                                ui.close();
                            }
                            if i > 0 && menu_item(ui, ic::UP, "Move up").clicked() {
                                self.acts.push(Act::Cmd(Cmd::QueueMove(i, false)));
                                ui.close();
                            }
                            if i + 1 < n && menu_item(ui, ic::DOWN, "Move down").clicked() {
                                self.acts.push(Act::Cmd(Cmd::QueueMove(i, true)));
                                ui.close();
                            }
                            if menu_item(ui, ic::CLOSE, "Remove from queue").clicked() {
                                self.acts.push(Act::Cmd(Cmd::Dequeue(i)));
                                ui.close();
                            }
                        });
                    }
                    if let Some((a, b)) = crate::ui::pages::reorder(ui, &rows, started, "up-next") {
                        self.move_queued(a, b);
                    }
                    ui.add_space(8.0);
                }
                if !upcoming.is_empty() {
                    let label = if from.is_empty() {
                        "NEXT UP".to_string()
                    } else {
                        format!("NEXT FROM {}", from.to_uppercase())
                    };
                    small_label(ui, &label);
                    for (j, t) in upcoming.iter().enumerate() {
                        let r = queue_row(ui, t, false, Id::unique(("n", j)));
                        if hover_ok(ui) && r.hovered() || r.context_menu_opened() {
                            let x = r.rect.right() - 16.0;
                            if row_icon(
                                ui,
                                pos2(x, r.rect.center().y),
                                ic::CLOSE,
                                Id::unique(("n-x", j)),
                                "Skip this one",
                            )
                            .clicked()
                            {
                                self.acts.push(Act::Cmd(Cmd::RemoveNext(j)));
                            }
                        }
                        if r.double_clicked() {
                            self.acts.push(Act::Cmd(Cmd::JumpNext(j)));
                        }
                        r.context_menu(|ui| {
                            if menu_item(ui, ic::PLAY, "Play now").clicked() {
                                self.acts.push(Act::Cmd(Cmd::JumpNext(j)));
                                ui.close();
                            }
                            if menu_item(ui, ic::QUEUE, "Play next").clicked() {
                                self.acts.push(Act::Cmd(Cmd::PlayNext(t.clone())));
                                ui.close();
                            }
                            if menu_item(ui, ic::CLOSE, "Skip this one").clicked() {
                                self.acts.push(Act::Cmd(Cmd::RemoveNext(j)));
                                ui.close();
                            }
                        });
                    }
                    ui.add_space(8.0);
                }
                if !autoplay.is_empty() && (self.pb.radio || upcoming.is_empty()) {
                    small_label(ui, "AUTOPLAY · SIMILAR SONGS");
                    for (k, t) in autoplay.iter().enumerate() {
                        let r = queue_row(ui, t, false, Id::unique(("a", k)));
                        if r.double_clicked() {
                            self.acts.push(Act::Play { key: "radio".into(), tracks: vec![t.clone()], index: 0 });
                        }
                        r.context_menu(|ui| {
                            if menu_item(ui, ic::PLAY, "Play now").clicked() {
                                self.acts.push(Act::Play { key: "radio".into(), tracks: vec![t.clone()], index: 0 });
                                ui.close();
                            }
                            if menu_item(ui, ic::QUEUE, "Add to queue").clicked() {
                                self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
                                ui.close();
                            }
                        });
                    }
                }
            });
        });
    }

    /// Readable name for a playback context key.
    pub(crate) fn context_title(&self, key: &str) -> String {
        if key == "liked" {
            return "Liked Songs".into();
        }
        if key == "history" {
            return "Recently played".into();
        }
        if let Some(c) = self.colls.get(key) {
            return c.title.clone();
        }
        if let Some(id) = key.strip_prefix("playlist:") {
            if let Some(p) = self.library.iter().find(|p| p.id == id) {
                return p.name.clone();
            }
        }
        if let Some(a) = self.artists.get(key) {
            return a.artist.name.clone();
        }
        String::new()
    }
}

pub(crate) fn volume_glyph(v: f32) -> &'static str {
    match v {
        v if v <= 0.001 => ic::MUTE,
        v if v < 0.33 => ic::VOL1,
        v if v < 0.66 => ic::VOL2,
        _ => ic::VOL3,
    }
}

pub(crate) fn queue_row(ui: &mut Ui, t: &Track, current: bool, id: Id) -> Response {
    queue_row_with(ui, t, current, id, Sense::click())
}

pub(crate) fn queue_row_with(ui: &mut Ui, t: &Track, current: bool, id: Id, sense: Sense) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let resp = ui.interact(rect, id, sense);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    if hover_ok(ui) && resp.hovered() {
        ui.painter().rect_filled(rect, 6, HOVER);
    }
    let a = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 19.0), vec2(38.0, 38.0));
    art(ui, a, t.image(64).as_deref(), 4, ic::NOTE);
    let tx = a.right() + 12.0;
    let maxw = rect.right() - tx - 10.0;
    let col = if current { ACCENT_HOT } else { TEXT };
    let g = line_galley(ui, &t.name, semi(13.0), col, maxw);
    ui.painter().galley(pos2(tx, rect.center().y - 17.0), g, col);
    let g = line_galley(ui, &t.artist_line(), body(12.0), DIM, maxw);
    ui.painter().galley(pos2(tx, rect.center().y + 2.0), g, DIM);
    resp
}

/// Thin horizontal bar with a knob on hover. Returns the response and, while the pointer is
/// pressed on it, the fraction under the pointer.
pub(crate) fn slider(ui: &mut Ui, rect: Rect, frac: f32, id: Id, on_accent: bool) -> (Response, Option<f32>) {
    let resp = ui.interact(rect, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let mut out = None;
    if resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked() || resp.drag_stopped() {
        if let Some(p) = resp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos()) {
            out = Some(((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
        }
    }
    let f = out.unwrap_or(frac).clamp(0.0, 1.0);
    let hot = resp.hovered() || resp.dragged();
    let line = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
    let (track, fill, knob) = if on_accent {
        (Color32::from_white_alpha(70), Color32::WHITE, Color32::WHITE)
    } else {
        (LINE_STRONG, if hot { ACCENT_HOT } else { ACCENT }, Color32::WHITE)
    };
    let p = ui.painter();
    p.rect_filled(line, 2, track);
    let filled = Rect::from_min_size(line.min, vec2(line.width() * f, line.height()));
    p.rect_filled(filled, 2, fill);
    let kc = pos2(filled.right(), line.center().y);
    if on_accent {
        if hot {
            p.circle_filled(kc, 6.0, knob);
        }
    } else {
        p.circle_filled(kc, if hot { 7.0 } else { 6.0 }, if hot { knob } else { fill });
        p.circle_filled(kc, if hot { 3.0 } else { 2.5 }, PANEL);
    }
    (resp, out)
}
