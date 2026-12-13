//! The queue page (everything that plays next, to manage it) and the listening history.

use crate::history::Played;
use crate::ui::*;

/// Where a row of the queue page sits, which decides what can be done with it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot {
    Now,
    Queued(usize),
    Next(usize),
    Auto(usize),
}

const ROW_H: f32 = 56.0;

impl App {
    pub(crate) fn page_queue(&mut self, ui: &mut Ui) {
        let queue = self.pb.queue.clone();
        let upcoming = self.pb.upcoming.clone();
        let autoplay = self.pb.autoplay.clone();
        let from = self.pb.context.as_deref().map(|k| self.context_title(k)).unwrap_or_default();
        let rest = self.pb.rest_total.max(upcoming.len());

        ui.add_space(6.0);
        overline(ui, ui.cursor().min, "PLAYBACK");
        ui.add_space(24.0);
        ui.label(egui::RichText::new("Queue").font(heavy(40.0)).color(TEXT));
        let mut meta = vec![plural(queue.len(), "song") + " queued"];
        if rest > 0 {
            meta.push(if from.is_empty() { format!("{rest} more") } else { format!("{rest} more from {from}") });
        }
        ui.label(egui::RichText::new(meta.join("  ·  ")).font(semi(14.0)).color(DIM));
        ui.add_space(26.0);

        let Some(now) = self.pb.track.clone() else {
            ui.label(
                egui::RichText::new("Nothing is playing. Play something, and what comes next shows up here.")
                    .font(body(14.0))
                    .color(DIM),
            );
            return;
        };

        section_head(ui, "Now playing", None);
        self.queue_line(ui, &now, Slot::Now, None, false);
        ui.add_space(26.0);

        let clear = if queue.is_empty() { None } else { Some("Clear queue") };
        if section_head(ui, "In your queue", clear) {
            self.pb.queue.clear();
            self.acts.push(Act::Cmd(Cmd::ClearQueue));
        }
        if queue.is_empty() {
            ui.label(
                egui::RichText::new(
                    "Songs you queue play next, before the rest of the list. Right-click any song and choose \
                     Add to queue or Play next, or use the + on a row below.",
                )
                .font(body(13.0))
                .color(DIMMER),
            );
        } else {
            ui.label(egui::RichText::new("Drag songs to reorder them.").font(body(12.5)).color(DIMMER));
            ui.add_space(6.0);
            let mut rows = Vec::with_capacity(queue.len());
            let mut started = None;
            for (i, t) in queue.iter().enumerate() {
                let r = self.queue_line(ui, t, Slot::Queued(i), Some(i + 1), true);
                if r.drag_started() {
                    started = Some(i);
                }
                rows.push(r.rect);
            }
            if let Some((a, b)) = reorder(ui, &rows, started, "queue-page") {
                self.move_queued(a, b);
            }
        }
        ui.add_space(26.0);

        if !upcoming.is_empty() {
            let title = if from.is_empty() { "Next up".to_owned() } else { format!("Next from {from}") };
            section_head(ui, &title, None);
            for (j, t) in upcoming.iter().enumerate() {
                self.queue_line(ui, t, Slot::Next(j), Some(j + 1), false);
            }
            if rest > upcoming.len() {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("and {} more", rest - upcoming.len())).font(body(13.0)).color(DIMMER),
                );
            }
            ui.add_space(26.0);
        }

        if !autoplay.is_empty() && (self.pb.radio || upcoming.is_empty()) {
            section_head(ui, "Autoplay: similar songs", None);
            for (k, t) in autoplay.iter().enumerate() {
                self.queue_line(ui, t, Slot::Auto(k), None, false);
            }
        }
    }

    /// Move queue item `from` to position `to`, here right away and in the player.
    pub(crate) fn move_queued(&mut self, from: usize, to: usize) {
        if from < self.pb.queue.len() && from != to {
            let t = self.pb.queue.remove(from);
            self.pb.queue.insert(to.min(self.pb.queue.len()), t);
        }
        self.acts.push(Act::Cmd(Cmd::QueueMoveTo(from, to)));
    }

    /// One row of the queue page: drag handle (for queued songs), number, art, title and
    /// artists, album, length, and buttons for what can be done with it.
    fn queue_line(&mut self, ui: &mut Ui, t: &Track, slot: Slot, num: Option<usize>, drag: bool) -> Response {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
        let id = Id::unique(("queue-line", format!("{slot:?}")));
        let sense = if drag { Sense::click_and_drag() } else { Sense::click() };
        let resp = ui.interact(rect, id, sense);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let hov = (hover_ok(ui) && ui.rect_contains_pointer(rect)) || resp.context_menu_opened() || resp.dragged();
        if hov {
            ui.painter().rect_filled(rect, 6, HOVER);
        }
        if drag && hov {
            ui.ctx().set_cursor_icon(if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        let cy = rect.center().y;
        let now = slot == Slot::Now;
        let mut x = rect.left() + 10.0;

        // Drag handle: two columns of dots.
        if drag {
            let col = if hov { DIM } else { DIMMER };
            for cx in [x + 3.0, x + 9.0] {
                for dy in [-6.0, 0.0, 6.0] {
                    ui.painter().circle_filled(pos2(cx, cy + dy), 1.6, col);
                }
            }
        }
        x += 20.0;
        let nc = pos2(x + 10.0, cy);
        if now && self.pb.playing {
            eq_bars(ui.painter(), nc, ui.ctx().input(|i| i.time));
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        } else if let Some(n) = num {
            ui.painter().text(nc, Align2::CENTER_CENTER, n.to_string(), body(12.5), DIM);
        }
        x += 30.0;
        let a = Rect::from_min_size(pos2(x, cy - 20.0), vec2(40.0, 40.0));
        art(ui, a, t.image(64).as_deref(), 4, ic::NOTE);
        x += 52.0;

        let buttons_w = 100.0;
        let len_w = 0.0;
        let album_w = if w > 760.0 { ((w - x + rect.left() - buttons_w - len_w) * 0.36).min(300.0) } else { 0.0 };
        let tw = rect.right() - buttons_w - len_w - album_w - x - 12.0;
        let tcol = if now { ACCENT_HOT } else { TEXT };
        let g = line_galley(ui, &t.name, semi(14.0), tcol, tw);
        ui.painter().galley(pos2(x, cy - 19.0), g, tcol);
        self.artist_links(ui, &t.artists, pos2(x, cy + 1.0), tw, body(12.5), DIM, hov, id);

        if album_w > 0.0 {
            if let Some(al) = &t.album {
                let ax = rect.right() - buttons_w - len_w - album_w;
                let r = ui.interact(
                    Rect::from_min_size(pos2(ax, cy - 10.0), vec2(album_w - 16.0, 20.0)),
                    id.with("album"),
                    Sense::click(),
                );
                let col = if r.hovered() { TEXT } else { DIM };
                let g = line_galley(ui, &al.name, body(13.0), col, album_w - 16.0);
                let gr = Rect::from_min_size(pos2(ax, cy - g.size().y / 2.0), g.size());
                ui.painter().galley(gr.min, g, col);
                if r.hovered() {
                    ui.painter().hline(gr.x_range(), gr.bottom(), Stroke::new(1.0, TEXT));
                }
                if r.clicked() && !al.id.is_empty() {
                    self.acts.push(Act::Go(Route::Album(al.id.clone())));
                }
                let _ = r.on_hover_cursor(CursorIcon::PointingHand);
            }
        }
        // The length, or while the row is hovered, buttons (right to left).
        let show_buttons = hov && !resp.dragged() && slot != Slot::Now;
        if !show_buttons {
            ui.painter().text(
                pos2(rect.right() - 16.0, cy),
                Align2::RIGHT_CENTER,
                model::fmt_ms(t.duration_ms),
                semi(12.5),
                DIM,
            );
        }
        if show_buttons {
            let mut bx = rect.right() - 22.0;
            let mut btn = |ui: &mut Ui, glyph: &str, tip: &str, salt: &str| {
                let r = row_icon(ui, pos2(bx, cy), glyph, id.with(salt), tip);
                bx -= 30.0;
                r.clicked()
            };
            match slot {
                Slot::Now => {}
                Slot::Queued(i) => {
                    if btn(ui, ic::CLOSE, "Remove from queue", "x") {
                        self.pb.queue.remove(i);
                        self.acts.push(Act::Cmd(Cmd::Dequeue(i)));
                    }
                    if i > 0 && btn(ui, ic::UP, "Move to top", "top") {
                        self.move_queued(i, 0);
                    }
                    if btn(ui, ic::PLAY, "Play now", "play") {
                        self.acts.push(Act::Cmd(Cmd::JumpQueue(i)));
                    }
                }
                Slot::Next(j) => {
                    if btn(ui, ic::CLOSE, "Skip this one", "x") {
                        self.acts.push(Act::Cmd(Cmd::RemoveNext(j)));
                    }
                    if btn(ui, ic::ADD, "Move to your queue, to play next", "q") {
                        self.acts.push(Act::Cmd(Cmd::NextToQueue(j)));
                    }
                    if btn(ui, ic::PLAY, "Play now", "play") {
                        self.acts.push(Act::Cmd(Cmd::JumpNext(j)));
                    }
                }
                Slot::Auto(_) => {
                    if btn(ui, ic::ADD, "Add to queue", "q") {
                        self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
                    }
                    if btn(ui, ic::PLAY, "Play now", "play") {
                        self.acts.push(Act::Play { key: "radio".into(), tracks: vec![t.clone()], index: 0 });
                    }
                }
            }
        }

        if resp.double_clicked() {
            match slot {
                Slot::Now => self.acts.push(Act::Cmd(Cmd::TogglePause)),
                Slot::Queued(i) => self.acts.push(Act::Cmd(Cmd::JumpQueue(i))),
                Slot::Next(j) => self.acts.push(Act::Cmd(Cmd::JumpNext(j))),
                Slot::Auto(_) => self.acts.push(Act::Play { key: "radio".into(), tracks: vec![t.clone()], index: 0 }),
            }
        }
        let n_queued = self.pb.queue.len();
        resp.context_menu(|ui| {
            match slot {
                Slot::Now => {}
                Slot::Queued(i) => {
                    if menu_item(ui, ic::PLAY, "Play now").clicked() {
                        self.acts.push(Act::Cmd(Cmd::JumpQueue(i)));
                        ui.close();
                    }
                    if i > 0 && menu_item(ui, ic::UP, "Move to top").clicked() {
                        self.move_queued(i, 0);
                        ui.close();
                    }
                    if i > 0 && menu_item(ui, ic::UP, "Move up").clicked() {
                        self.move_queued(i, i - 1);
                        ui.close();
                    }
                    if i + 1 < n_queued && menu_item(ui, ic::DOWN, "Move down").clicked() {
                        self.move_queued(i, i + 1);
                        ui.close();
                    }
                    if i + 1 < n_queued && menu_item(ui, ic::DOWN, "Move to bottom").clicked() {
                        self.move_queued(i, n_queued - 1);
                        ui.close();
                    }
                    if menu_item(ui, ic::CLOSE, "Remove from queue").clicked() {
                        self.pb.queue.remove(i);
                        self.acts.push(Act::Cmd(Cmd::Dequeue(i)));
                        ui.close();
                    }
                }
                Slot::Next(j) => {
                    if menu_item(ui, ic::PLAY, "Play now").clicked() {
                        self.acts.push(Act::Cmd(Cmd::JumpNext(j)));
                        ui.close();
                    }
                    if menu_item(ui, ic::QUEUE, "Move to your queue").clicked() {
                        self.acts.push(Act::Cmd(Cmd::NextToQueue(j)));
                        ui.close();
                    }
                    if menu_item(ui, ic::CLOSE, "Skip this one").clicked() {
                        self.acts.push(Act::Cmd(Cmd::RemoveNext(j)));
                        ui.close();
                    }
                }
                Slot::Auto(_) => {
                    if menu_item(ui, ic::PLAY, "Play now").clicked() {
                        self.acts.push(Act::Play { key: "radio".into(), tracks: vec![t.clone()], index: 0 });
                        ui.close();
                    }
                    if menu_item(ui, ic::ADD, "Add to queue").clicked() {
                        self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
                        ui.close();
                    }
                }
            }
            self.go_menu_items(ui, t);
        });
        resp
    }

    /// "Go to artist" and "Go to album" menu entries.
    fn go_menu_items(&mut self, ui: &mut Ui, t: &Track) {
        if let Some(a) = t.artists.first().filter(|a| !a.id.is_empty()) {
            if menu_item(ui, ic::PERSON, "Go to artist").clicked() {
                self.acts.push(Act::Go(Route::Artist(a.id.clone())));
                ui.close();
            }
        }
        if let Some(al) = t.album.as_ref().filter(|a| !a.id.is_empty()) {
            if menu_item(ui, ic::ALBUM, "Go to album").clicked() {
                self.acts.push(Act::Go(Route::Album(al.id.clone())));
                ui.close();
            }
        }
    }

    pub(crate) fn page_history(&mut self, ui: &mut Ui) {
        if !self.history_asked {
            self.history_asked = true;
            self.be.send(Cmd::History);
        }
        ui.add_space(6.0);
        overline(ui, ui.cursor().min, "YOUR MUSIC");
        ui.add_space(24.0);
        ui.label(egui::RichText::new("Recently played").font(heavy(40.0)).color(TEXT));
        let today = chrono::Local::now().date_naive();
        let n_today = self.history.iter().filter(|p| local_time(p.at).is_some_and(|d| d.date_naive() == today)).count();
        let mins: u64 = self.history.iter().map(|p| p.track.duration_ms).sum::<u64>() / 60_000;
        let meta = format!(
            "{}  ·  {} today  ·  {} of listening",
            plural(self.history.len(), "play"),
            n_today,
            if mins >= 120 { format!("{} hours", mins / 60) } else { format!("{mins} minutes") }
        );
        ui.label(egui::RichText::new(meta).font(semi(14.0)).color(DIM));
        ui.add_space(18.0);

        let q = self.history_filter.trim().to_lowercase();
        let list: Vec<&Played> = self
            .history
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.track.name.to_lowercase().contains(&q)
                    || p.track.artists.iter().any(|a| a.name.to_lowercase().contains(&q))
                    || p.track.album.as_ref().is_some_and(|a| a.name.to_lowercase().contains(&q))
            })
            .collect();
        let tracks: Vec<Track> = list.iter().map(|p| p.track.clone()).collect();
        let ats: Vec<u64> = list.iter().map(|p| p.at).collect();
        let contexts: Vec<Option<String>> = list.iter().map(|p| p.context.clone()).collect();
        drop(list);

        let mut clear = false;
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(124.0, 40.0), Sense::hover());
            if accent_pill(ui, r, "Play all", Id::unique("history-play")).clicked() && !tracks.is_empty() {
                self.acts.push(Act::Play { key: "history".into(), tracks: tracks.clone(), index: 0 });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.history.is_empty() {
                    let armed_id = Id::unique("history-clear-armed");
                    let now = ui.input(|i| i.time);
                    let armed = ui.data(|d| d.get_temp::<f64>(armed_id)).is_some_and(|t| now - t < 4.0);
                    let label = if armed { "Click again to clear" } else { "Clear history" };
                    let g = ui.painter().layout_no_wrap(label.into(), semi(13.0), TEXT);
                    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 34.0), Sense::hover());
                    if ghost_pill(ui, r, label, Id::unique("history-clear")).clicked() {
                        if armed {
                            clear = true;
                            ui.data_mut(|d| d.remove::<f64>(armed_id));
                        } else {
                            ui.data_mut(|d| d.insert_temp(armed_id, now));
                        }
                    }
                    if armed {
                        ui.ctx().request_repaint_after(Duration::from_millis(500));
                    }
                    ui.add_space(10.0);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.history_filter)
                        .hint_text("Filter songs, artists or albums")
                        .desired_width(240.0)
                        .margin(Margin::symmetric(10, 8)),
                );
            });
        });
        if clear {
            self.history.clear();
            self.be.send(Cmd::ClearHistory);
        }
        ui.add_space(14.0);

        if self.history.is_empty() {
            ui.label(
                egui::RichText::new(
                    "Songs you play show up here once they've played for 30 seconds. Your history stays on \
                     this PC.",
                )
                .font(body(14.0))
                .color(DIM),
            );
            return;
        }
        if tracks.is_empty() {
            ui.label(egui::RichText::new("Nothing matches.").font(body(13.0)).color(DIMMER));
            return;
        }

        let mut day = None;
        for i in 0..tracks.len() {
            let when = local_time(ats[i]);
            let d = when.map(|w| w.date_naive());
            if d != day || i == 0 {
                day = d;
                if i > 0 {
                    ui.add_space(14.0);
                }
                let label = d.map(|d| day_label(d, today)).unwrap_or_default();
                ui.label(egui::RichText::new(label).font(heavy(18.0)).color(TEXT));
                ui.add_space(6.0);
            }
            let time = when.map(|w| w.format("%H:%M").to_string()).unwrap_or_default();
            self.history_line(ui, &tracks, i, &time, contexts[i].as_deref(), ats[i]);
        }
    }

    fn history_line(&mut self, ui: &mut Ui, tracks: &[Track], i: usize, time: &str, ctx: Option<&str>, at: u64) {
        let t = &tracks[i];
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let id = Id::unique(("history-line", at, i));
        let resp = ui.interact(rect, id, Sense::click());
        let hov = (hover_ok(ui) && ui.rect_contains_pointer(rect)) || resp.context_menu_opened();
        if hov {
            ui.painter().rect_filled(rect, 6, HOVER);
        }
        let cy = rect.center().y;
        let cur = self.cur_uri().as_deref() == Some(t.uri.as_str());
        ui.painter().text(pos2(rect.left() + 12.0, cy), Align2::LEFT_CENTER, time, body(12.5), DIM);
        let mut x = rect.left() + 64.0;
        let a = Rect::from_min_size(pos2(x, cy - 20.0), vec2(40.0, 40.0));
        art(ui, a, t.image(64).as_deref(), 4, ic::NOTE);
        x += 52.0;

        let right_w = 130.0;
        let from_w = if w > 760.0 { ((w - x + rect.left() - right_w) * 0.36).min(300.0) } else { 0.0 };
        let tw = rect.right() - right_w - from_w - x - 12.0;
        let tcol = if cur { ACCENT_HOT } else { TEXT };
        let g = line_galley(ui, &t.name, semi(14.0), tcol, tw);
        ui.painter().galley(pos2(x, cy - 19.0), g, tcol);
        self.artist_links(ui, &t.artists, pos2(x, cy + 1.0), tw, body(12.5), DIM, hov, id);

        // Where it was played from, or its album.
        if from_w > 0.0 {
            let fx = rect.right() - right_w - from_w;
            let title = ctx.map(|k| self.context_title(k)).filter(|s| !s.is_empty());
            let (label, route) = match (&title, ctx) {
                (Some(s), Some(k)) => (s.clone(), Route::from_key(k)),
                _ => match &t.album {
                    Some(al) if !al.id.is_empty() => (al.name.clone(), Some(Route::Album(al.id.clone()))),
                    _ => (String::new(), None),
                },
            };
            if !label.is_empty() {
                let r = ui.interact(
                    Rect::from_min_size(pos2(fx, cy - 10.0), vec2(from_w - 16.0, 20.0)),
                    id.with("from"),
                    Sense::click(),
                );
                let col = if r.hovered() { TEXT } else { DIM };
                let g = line_galley(ui, &label, body(13.0), col, from_w - 16.0);
                let gr = Rect::from_min_size(pos2(fx, cy - g.size().y / 2.0), g.size());
                ui.painter().galley(gr.min, g, col);
                if r.hovered() && route.is_some() {
                    ui.painter().hline(gr.x_range(), gr.bottom(), Stroke::new(1.0, TEXT));
                }
                if let Some(rt) = route {
                    if r.clicked() {
                        self.acts.push(Act::Go(rt));
                    }
                    let _ = r.on_hover_cursor(CursorIcon::PointingHand);
                }
            }
        }

        if hov {
            let q = row_icon(ui, pos2(rect.right() - 22.0, cy), ic::ADD, id.with("q"), "Add to queue");
            if q.clicked() {
                self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
            }
            let p = row_icon(ui, pos2(rect.right() - 52.0, cy), ic::PLAY, id.with("p"), "Play");
            if p.clicked() {
                self.acts.push(Act::Play { key: "history".into(), tracks: tracks.to_vec(), index: i });
            }
        } else {
            ui.painter().text(
                pos2(rect.right() - 16.0, cy),
                Align2::RIGHT_CENTER,
                model::fmt_ms(t.duration_ms),
                semi(12.5),
                DIM,
            );
        }

        if resp.double_clicked() {
            self.acts.push(Act::Play { key: "history".into(), tracks: tracks.to_vec(), index: i });
        }
        resp.context_menu(|ui| {
            if menu_item(ui, ic::PLAY, "Play").clicked() {
                self.acts.push(Act::Play { key: "history".into(), tracks: tracks.to_vec(), index: i });
                ui.close();
            }
            if menu_item(ui, ic::QUEUE, "Play next").clicked() {
                self.acts.push(Act::Cmd(Cmd::PlayNext(t.clone())));
                ui.close();
            }
            if menu_item(ui, ic::ADD, "Add to queue").clicked() {
                self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
                ui.close();
            }
            self.go_menu_items(ui, t);
            if menu_item(ui, ic::CLOSE, "Remove from history").clicked() {
                self.history.retain(|p| p.at != at);
                self.be.send(Cmd::ForgetPlay(at));
                ui.close();
            }
        });
    }
}

/// Drag-to-reorder for a list of rows laid out top to bottom. `started` is the row whose drag
/// began this frame. While dragging, a line shows where the row will land; when it is dropped,
/// returns (from, to) as queue positions.
pub(crate) fn reorder(ui: &mut Ui, rows: &[Rect], started: Option<usize>, salt: &str) -> Option<(usize, usize)> {
    let key = Id::unique(("reorder", salt));
    if let Some(i) = started {
        ui.data_mut(|d| d.insert_temp(key, i));
    }
    let from = ui.data(|d| d.get_temp::<usize>(key))?;
    if from >= rows.len() {
        ui.data_mut(|d| d.remove::<usize>(key));
        return None;
    }
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let down = ui.input(|i| i.pointer.primary_down());
    // Where it would go: before the first row whose middle is below the pointer.
    let slot = pointer.map(|p| rows.iter().take_while(|r| r.center().y < p.y).count()).unwrap_or(from);
    let to = if slot > from { slot - 1 } else { slot };
    if !down {
        ui.data_mut(|d| d.remove::<usize>(key));
        return (to != from).then_some((from, to));
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    if to != from {
        let y = if slot == 0 { rows[0].top() } else { rows[slot - 1].bottom() };
        let x = rows[0].x_range();
        ui.painter().hline(x.min + 6.0..=x.max - 6.0, y, Stroke::new(2.0, ACCENT_HOT));
        ui.painter().circle_filled(pos2(x.min + 6.0, y), 4.0, ACCENT_HOT);
    }
    ui.painter().rect_stroke(rows[from], 6, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    // Scroll while dragging near the top or bottom edge.
    if let Some(p) = pointer {
        let clip = ui.clip_rect();
        let edge = 48.0;
        let dy = if p.y < clip.top() + edge {
            (clip.top() + edge - p.y) * 0.4
        } else if p.y > clip.bottom() - edge {
            -(p.y - (clip.bottom() - edge)) * 0.4
        } else {
            0.0
        };
        if dy != 0.0 {
            ui.scroll_with_delta(vec2(0.0, dy));
        }
    }
    ui.ctx().request_repaint();
    None
}

fn plural(n: usize, w: &str) -> String {
    format!("{n} {w}{}", if n == 1 { "" } else { "s" })
}

fn local_time(at: u64) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::from_timestamp(at as i64, 0).map(|d| d.with_timezone(&chrono::Local))
}

/// "Today", "Yesterday", a weekday within the last week, else the date.
fn day_label(d: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let ago = (today - d).num_days();
    match ago {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => d.format("%A").to_string(),
        _ if d.year() == today.year() => d.format("%-d %B").to_string(),
        _ => d.format("%-d %B %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn day_labels() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let d = |m, dd| NaiveDate::from_ymd_opt(2026, m, dd).unwrap();
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(d(12, 12), today), "Yesterday");
        assert_eq!(day_label(d(12, 9), today), "Wednesday");
        assert_eq!(day_label(d(11, 2), today), "2 November");
        assert_eq!(day_label(NaiveDate::from_ymd_opt(2025, 1, 5).unwrap(), today), "5 January 2025");
    }
}
