//! Track lists and the card shelves used on most pages.

use crate::ui::*;

impl App {
    /// A rounded panel with a title, sized to its contents.
    pub(crate) fn panel<R>(&mut self, ui: &mut Ui, title: &str, add: impl FnOnce(&mut Self, &mut Ui) -> R) -> R {
        let r = Frame::new()
            .fill(PANEL)
            .corner_radius(R_PANEL)
            .inner_margin(Margin { left: 18, right: 18, top: 16, bottom: 6 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(title).font(semi(15.0)).color(TEXT));
                ui.add_space(12.0);
                add(self, ui)
            })
            .inner;
        ui.add_space(18.0);
        r
    }

    /// Play/pause pill and shuffle circle under a page header.
    pub(crate) fn hero_buttons(&mut self, ui: &mut Ui, at: Pos2, key: &str, tracks: &[Track], label: &str) {
        let here = self.is_ctx(key);
        let playing = here && self.pb.playing;
        let br = Rect::from_min_size(at, vec2(124.0, 44.0));
        if accent_pill(ui, br, if playing { "Pause" } else { label }, Id::unique(("hero-play", key))).clicked()
            && !tracks.is_empty()
        {
            self.acts.push(if here { Act::Cmd(Cmd::TogglePause) } else { Act::PlayKey(key.to_owned()) });
        }
        let c = pos2(br.right() + 34.0, br.center().y);
        let tip = if self.pb.shuffle { "Disable shuffle" } else { "Enable shuffle" };
        if outline_circle(ui, c, 22.0, ic::SHUFFLE, self.pb.shuffle, Id::unique(("hero-shuffle", key)), tip).clicked() {
            self.acts.push(Act::Cmd(Cmd::Shuffle(!self.pb.shuffle)));
        }
    }

    pub(crate) fn track_list(&mut self, ui: &mut Ui, key: &str, tracks: &[Track], o: ListOpts) {
        // The playlist whose songs can be moved and removed here, if this is one.
        let editing = key.strip_prefix("playlist:").filter(|_| o.edit);
        let mut drag_from = None;
        let w = ui.available_width();
        let row_h = 56.0;
        let pad = 10.0;
        let num_w = if o.numbers { 34.0 } else { 0.0 };
        let right_w = 150.0;
        let album_w = if o.album && w > 700.0 { ((w - num_w - right_w) * 0.32).min(320.0) } else { 0.0 };
        let title_x = pad + num_w;
        let title_w = w - title_x - album_w - right_w - 20.0;

        if o.header {
            let (r, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
            let y = r.center().y;
            let head = |ui: &Ui, x: f32, t: &str| {
                let g = spaced(ui, t, semi(11.0), DIMMER, 1.4);
                ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, DIMMER);
            };
            if o.numbers {
                head(ui, r.left() + pad + 2.0, "#");
            }
            head(ui, r.left() + title_x + if o.art { 52.0 } else { 0.0 }, "TITLE");
            if album_w > 0.0 {
                head(ui, r.right() - right_w - album_w, "ALBUM");
            }
            ui.painter().text(pos2(r.right() - 104.0, y), Align2::RIGHT_CENTER, ic::CLOCK, icon(12.0), DIMMER);
            ui.painter().hline(r.left() + pad..=r.right() - pad, r.bottom(), Stroke::new(1.0, LINE));
            ui.add_space(6.0);
        }

        let cur = self.cur_uri();
        let playing = self.pb.playing;
        let can_hover = hover_ok(ui);
        let origin = ui.cursor().min;
        let clip = ui.clip_rect();
        let n = tracks.len();
        // Only rows inside the viewport are laid out; art for rows just outside it is
        // requested early so it's ready by the time it scrolls in.
        let first = (((clip.top() - origin.y) / row_h).floor().max(0.0) as usize).min(n);
        let last = ((((clip.bottom() - origin.y) / row_h).ceil().max(0.0)) as usize).min(n);
        if o.art {
            let ahead = 14;
            for i in first.saturating_sub(ahead)..(last + ahead).min(n) {
                if i < first || i >= last {
                    if let Some(u) = tracks[i].image(64) {
                        prefetch(ui, &u, 40.0);
                    }
                }
            }
        }
        for i in first..last {
            let t = &tracks[i];
            let rect = Rect::from_min_size(origin + vec2(0.0, i as f32 * row_h), vec2(w, row_h));
            let id = Id::unique(("row", key, i));
            let sense = if editing.is_some() { Sense::click_and_drag() } else { Sense::click() };
            let resp = ui.interact(rect, id, sense);
            if resp.drag_started_by(egui::PointerButton::Primary) {
                drag_from = Some(i);
            }
            let hov = (can_hover && ui.rect_contains_pointer(rect)) || resp.context_menu_opened();
            let is_cur = cur.as_deref() == Some(t.uri.as_str());
            let dimmed = !t.playable();
            if hov {
                ui.painter().rect_filled(rect, 6, HOVER);
            }
            let cy = rect.center().y;

            if o.numbers {
                let c = pos2(rect.left() + pad + 8.0, cy);
                if hov && editing.is_some() {
                    drag_dots(ui.painter(), c, DIM);
                    if ui.rect_contains_pointer(Rect::from_center_size(c, vec2(28.0, row_h))) {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
                    }
                } else if is_cur && playing {
                    eq_bars(ui.painter(), c, ui.ctx().input(|i| i.time));
                    ui.ctx().request_repaint_after(Duration::from_millis(80));
                } else {
                    let col = if is_cur { ACCENT_HOT } else { DIM };
                    ui.painter().text(c, Align2::CENTER_CENTER, format!("{:02}", i + 1), body(12.5), col);
                }
            }

            let mut x = rect.left() + title_x;
            if o.art {
                let a = Rect::from_min_size(pos2(x, cy - 20.0), vec2(40.0, 40.0));
                art(ui, a, t.image(64).as_deref(), 4, ic::NOTE);
                x += 52.0;
            }
            let tw = title_w - (x - rect.left() - title_x);
            let tcol = if dimmed {
                DIMMER
            } else if is_cur {
                ACCENT_HOT
            } else {
                TEXT
            };
            let g = line_galley(ui, &t.name, semi(14.0), tcol, tw);
            ui.painter().galley(pos2(x, cy - 19.0), g, tcol);
            let mut ax = x;
            if t.explicit {
                let b = Rect::from_min_size(pos2(ax, cy + 3.0), vec2(14.0, 14.0));
                ui.painter().rect_filled(b, 2, DIM);
                ui.painter().text(b.center(), Align2::CENTER_CENTER, "E", semi(9.5), PANEL);
                ax += 20.0;
            }
            let acol = if dimmed { DIMMER } else { DIM };
            self.artist_links(ui, &t.artists, pos2(ax, cy + 1.0), x + tw - ax, body(12.5), acol, hov, id);

            if album_w > 0.0 {
                if let Some(al) = &t.album {
                    let ax = rect.right() - right_w - album_w;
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

            // Duration, play square, add-to-queue square.
            ui.painter().text(
                pos2(rect.right() - 92.0, cy),
                Align2::RIGHT_CENTER,
                model::fmt_ms(t.duration_ms),
                semi(12.5),
                if dimmed { DIMMER } else { TEXT },
            );
            if !dimmed {
                let pr = Rect::from_center_size(pos2(rect.right() - 62.0, cy), vec2(26.0, 26.0));
                let presp = ui.interact(pr, id.with("play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let hot = presp.hovered();
                ui.painter().rect_filled(pr, 5, if hot { ACCENT } else { RAISED });
                ui.painter().rect_stroke(
                    pr,
                    5,
                    Stroke::new(1.0, if hot { ACCENT } else { LINE_STRONG }),
                    egui::StrokeKind::Inside,
                );
                play_glyph(ui.painter(), pr.center(), 8.0, is_cur && playing, if hot { ON_ACCENT } else { ACCENT_HOT });
                if presp.clicked() {
                    self.acts.push(if is_cur {
                        Act::Cmd(Cmd::TogglePause)
                    } else {
                        Act::Play { key: key.to_owned(), tracks: tracks.to_vec(), index: i }
                    });
                }
                let qr = Rect::from_center_size(pos2(rect.right() - 28.0, cy), vec2(26.0, 26.0));
                let qresp = ui
                    .interact(qr, id.with("queue"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Add to queue");
                if qresp.hovered() {
                    ui.painter().rect_filled(qr, 5, ACTIVE);
                }
                ui.painter().text(
                    qr.center(),
                    Align2::CENTER_CENTER,
                    ic::ADD,
                    icon(11.0),
                    if qresp.hovered() { TEXT } else { DIM },
                );
                if qresp.clicked() {
                    self.acts.push(Act::Cmd(Cmd::Enqueue(t.clone())));
                }
            }

            if resp.double_clicked() && !dimmed {
                self.acts.push(Act::Play { key: key.to_owned(), tracks: tracks.to_vec(), index: i });
            }
            resp.context_menu(|ui| {
                if menu_item(ui, ic::PLAY, "Play").clicked() {
                    self.acts.push(Act::Play { key: key.to_owned(), tracks: tracks.to_vec(), index: i });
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
                // (Only songs on Spotify have an id; files can't be added to its playlists.)
                if !t.id.is_empty() {
                    sub_menu(ui, ic::LIST, "Add to playlist", |ui| self.add_to_menu(ui, t, editing));
                }
                if let Some(pl) = editing {
                    self.playlist_menu_items(ui, pl, tracks, i);
                }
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
                if let Some(p) = crate::local::path_of(&t.uri) {
                    if menu_item(ui, ic::FOLDER, "Show in folder").clicked() {
                        show_in_folder(&p);
                        ui.close();
                    }
                }
                if !t.id.is_empty() {
                    if menu_item(ui, ic::COPY, "Copy link").clicked() {
                        let kind = if t.kind.is_empty() { "track" } else { &t.kind };
                        ui.ctx().copy_text(format!("https://open.spotify.com/{kind}/{}", t.id));
                        self.toasts.push(("Link copied".into(), Instant::now()));
                        ui.close();
                    }
                    let saved = self.saved.get(&t.id).copied().unwrap_or(key == "liked");
                    let (g, l) = if saved {
                        (ic::HEART_FILL, "Remove from Liked Songs")
                    } else {
                        (ic::HEART, "Save to Liked Songs")
                    };
                    if menu_item(ui, g, l).clicked() {
                        self.acts.push(Act::Cmd(Cmd::SetSaved(t.id.clone(), !saved)));
                        ui.close();
                    }
                }
            });
        }
        if let Some(pl) = editing {
            let rows: Vec<Rect> =
                (0..n).map(|i| Rect::from_min_size(origin + vec2(0.0, i as f32 * row_h), vec2(w, row_h))).collect();
            if let Some((from, to)) = crate::ui::pages::reorder(ui, &rows, drag_from, key) {
                self.move_in_playlist(pl, tracks, from, to);
            }
        }
        ui.allocate_space(vec2(w, n as f32 * row_h));
    }

    fn move_in_playlist(&mut self, id: &str, tracks: &[Track], from: usize, to: usize) {
        let uri = tracks[from].uri.clone();
        self.acts.push(Act::EditPlaylist(id.to_owned(), Edit::Move { uri, from, to }));
    }

    /// The playlists a song can be added to, in the sidebar's order. `open` is the playlist it's
    /// being added from, which is left out.
    fn add_to_menu(&mut self, ui: &mut Ui, t: &Track, open: Option<&str>) {
        let lists: Vec<(String, String)> = self
            .sorted_items(Some(LibKind::Playlist), "")
            .into_iter()
            .filter_map(|it| Some((it.key.strip_prefix("playlist:")?.to_owned(), it.title)))
            .filter(|(id, _)| Some(id.as_str()) != open && self.can_edit(id))
            .collect();
        if lists.is_empty() {
            small_label(ui, "NO PLAYLISTS TO ADD TO");
        }
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (id, title) in lists {
                if menu_item(ui, ic::LIST, &title).clicked() {
                    self.acts.push(Act::EditPlaylist(id, Edit::Add(t.clone())));
                    ui.close();
                }
            }
        });
    }

    /// Menu entries for song `i` of a playlist the user can change.
    fn playlist_menu_items(&mut self, ui: &mut Ui, id: &str, tracks: &[Track], i: usize) {
        let t = &tracks[i];
        let last = tracks.len() - 1;
        if last > 0 {
            sub_menu(ui, ic::SORT, "Move", |ui| {
                let spots = [
                    (ic::UP, "To the top", i > 0, 0),
                    (ic::UP, "Up", i > 0, i.saturating_sub(1)),
                    (ic::DOWN, "Down", i < last, i + 1),
                    (ic::DOWN, "To the bottom", i < last, last),
                ];
                for (glyph, label, possible, to) in spots {
                    if possible && menu_item(ui, glyph, label).clicked() {
                        self.move_in_playlist(id, tracks, i, to);
                        ui.close();
                    }
                }
            });
        }
        // The Web API removes songs by URI, which doesn't work for local files.
        if !t.is_local {
            let copies = tracks.iter().filter(|x| x.uri == t.uri).count();
            let label = match copies {
                1 => "Remove from this playlist".to_owned(),
                n => format!("Remove all {n} copies from this playlist"),
            };
            if menu_item(ui, ic::CLOSE, &label).clicked() {
                self.acts.push(Act::EditPlaylist(id.to_owned(), Edit::Remove(t.clone())));
                ui.close();
            }
        }
    }

    /// Comma-separated, individually clickable artist names, elided to `max_w`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn artist_links(
        &mut self,
        ui: &mut Ui,
        artists: &[model::ArtistRef],
        pos: Pos2,
        max_w: f32,
        font: FontId,
        col: Color32,
        row_hovered: bool,
        id: Id,
    ) {
        let mut x = pos.x;
        let right = pos.x + max_w;
        for (j, a) in artists.iter().enumerate() {
            if x >= right - 8.0 {
                break;
            }
            let last = j + 1 == artists.len();
            let g = line_galley(ui, &a.name, font.clone(), col, right - x);
            let r = Rect::from_min_size(pos2(x, pos.y), g.size());
            let resp = ui.interact(r, id.with(("artist", j)), Sense::click());
            let c = if resp.hovered() || row_hovered { TEXT } else { col };
            let gw = g.size().x;
            ui.painter().galley(r.min, g, c);
            if resp.hovered() {
                ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, TEXT));
            }
            if resp.clicked() && !a.id.is_empty() {
                self.acts.push(Act::Go(Route::Artist(a.id.clone())));
            }
            let _ = resp.on_hover_cursor(CursorIcon::PointingHand);
            x += gw;
            if !last {
                let sep = ui.painter().layout_no_wrap(", ".into(), font.clone(), c);
                let sw = sep.size().x;
                ui.painter().galley(pos2(x, pos.y), sep, c);
                x += sw;
            }
        }
    }

    pub(crate) fn shelf_layout(ui: &Ui) -> (usize, f32, f32) {
        let w = ui.available_width();
        let gap = 16.0;
        let n = (((w + gap) / (150.0 + gap)).floor() as usize).max(2);
        let cw = (w - gap * (n as f32 - 1.0)) / n as f32;
        (n, cw, gap)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        id: Id,
        image: Option<&str>,
        round: bool,
        title: &str,
        subtitle: &str,
        play_key: Option<(String, bool)>,
    ) -> Response {
        let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hov = hover_ok(ui) && ui.rect_contains_pointer(rect);
        let a = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width()));
        let r = if round { (a.width() / 2.0) as u8 } else { R_CARD };
        art(ui, a, image, r, if round { ic::PERSON } else { ic::NOTE });
        if hov {
            ui.painter().rect_filled(a, r, Color32::from_black_alpha(60));
        }
        let g = line_galley(ui, title, semi(13.5), TEXT, rect.width());
        ui.painter().galley(pos2(rect.left(), a.bottom() + 10.0), g, TEXT);
        let g = line_galley(ui, subtitle, body(12.0), DIM, rect.width());
        ui.painter().galley(pos2(rect.left(), a.bottom() + 30.0), g, DIM);
        if let Some((key, here)) = play_key {
            let playing = here && self.pb.playing;
            let c = a.right_bottom() - vec2(26.0, 26.0);
            // The button's spot always plays, even in a frame where hover is off and it isn't
            // drawn, so a click there never falls through to the card and opens it instead.
            let clicked = if hov || playing {
                play_dot(ui, c, 40.0, playing, id.with("play")).clicked()
            } else {
                ui.interact(Rect::from_center_size(c, vec2(40.0, 40.0)), id.with("play"), Sense::click()).clicked()
            };
            if clicked {
                self.acts.push(if here { Act::Cmd(Cmd::TogglePause) } else { Act::PlayKey(key) });
                return resp.clone();
            }
        }
        resp
    }

    /// One row of cards: as many as fit, or under a `rail_head`, all of them, scrolled sideways.
    pub(crate) fn shelf<T>(
        &mut self,
        ui: &mut Ui,
        items: &[T],
        mut f: impl FnMut(&mut Self, &mut Ui, Rect, usize, &T),
    ) {
        let (n, cw, gap) = Self::shelf_layout(ui);
        let ch = cw + 52.0;
        let origin = ui.cursor().min;
        let row = Rect::from_min_size(origin, vec2(ui.available_width(), ch));
        if let Some((head, id)) = self.rail.take() {
            ui.allocate_space(row.size());
            ui.add_space(8.0);
            if ui.is_rect_visible(row) || ui.is_rect_visible(head) {
                let step = cw + gap;
                let x = rail_scroll(ui, head, row, id, (items.len(), n), step);
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(row));
                inner.set_clip_rect(row.intersect(ui.clip_rect()));
                for (i, it) in items.iter().enumerate() {
                    let rect = Rect::from_min_size(origin + vec2(i as f32 * step - x, 0.0), vec2(cw, ch));
                    if rect.right() > row.left() && rect.left() < row.right() {
                        f(self, &mut inner, rect, i, it);
                    }
                }
            }
            return;
        }
        let items = if ui.is_rect_visible(row) { items } else { &items[..0] };
        for (i, it) in items.iter().take(n).enumerate() {
            let rect = Rect::from_min_size(origin + vec2(i as f32 * (cw + gap), 0.0), vec2(cw, ch));
            f(self, ui, rect, i, it);
        }
        ui.allocate_space(vec2(ui.available_width(), ch));
        ui.add_space(8.0);
    }

    /// A heading for the `shelf` that follows, which gets arrows to scroll it with.
    pub(crate) fn rail_head(&mut self, ui: &mut Ui, title: &str) {
        let w = ui.available_width();
        let g = line_galley(ui, title, heavy(20.0), TEXT, w - 84.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y.max(30.0)), Sense::hover());
        ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, TEXT);
        ui.add_space(12.0);
        self.rail = Some((r, Id::unique(("rail", title))));
    }

    /// Cards from Spotify's home page: click to open, or play from the button.
    pub(crate) fn spotify_cards(&mut self, ui: &mut Ui, title: &str, cards: &[Card]) {
        let cur = self.cur_uri();
        // Like other songs on Home, they play on their own, followed by radio.
        let songs = |i: usize| {
            let tracks: Vec<Track> = cards.iter().filter_map(|c| c.track.clone()).collect();
            let index = cards[..i].iter().filter(|c| c.track.is_some()).count();
            Act::Play { key: format!("home:{title}"), tracks, index }
        };
        self.shelf(ui, cards, |s, ui, rect, i, c| {
            let here = match &c.track {
                Some(t) => cur.as_deref() == Some(t.uri.as_str()),
                None => s.is_ctx(&c.key),
            };
            let round = c.key.starts_with("artist:");
            let id = Id::unique(("spcard", title, i));
            if c.key == "liked" {
                let r = s.card(ui, rect, id, None, false, &c.title, &c.subtitle, Some((c.key.clone(), here)));
                let a = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width()));
                if !(ui.rect_contains_pointer(rect) || here && s.pb.playing) {
                    liked_art(ui.painter(), a, R_CARD);
                }
                if r.clicked() {
                    s.acts.push(Act::Go(Route::Liked));
                }
                return;
            }
            let acts = s.acts.len();
            let key = Some((c.key.clone(), here));
            let r = s.card(ui, rect, id, c.image.as_deref(), round, &c.title, &c.subtitle, key);
            if s.acts.len() > acts {
                // The play button. (A song plays from this row, not as a page of its own.)
                if c.track.is_some() && !here {
                    s.acts.truncate(acts);
                    s.acts.push(songs(i));
                }
                return;
            }
            if r.clicked() {
                let to = match &c.track {
                    Some(t) => t.album.as_ref().filter(|a| !a.id.is_empty()).map(|a| Route::Album(a.id.clone())),
                    None => Route::from_key(&c.key),
                };
                s.acts.extend(to.map(Act::Go));
            }
            if r.double_clicked() && c.track.is_some() {
                s.acts.push(songs(i));
            }
        });
    }

    /// Like `shelf`, but wrapping onto as many rows as the items need.
    pub(crate) fn card_grid<T>(
        &mut self,
        ui: &mut Ui,
        items: &[T],
        mut f: impl FnMut(&mut Self, &mut Ui, Rect, usize, &T),
    ) {
        let (n, cw, gap) = Self::shelf_layout(ui);
        let ch = cw + 52.0;
        for (row, chunk) in items.chunks(n).enumerate() {
            let origin = ui.cursor().min;
            let r = Rect::from_min_size(origin, vec2(ui.available_width(), ch));
            if ui.is_rect_visible(r) {
                for (i, it) in chunk.iter().enumerate() {
                    let rect = Rect::from_min_size(origin + vec2(i as f32 * (cw + gap), 0.0), vec2(cw, ch));
                    f(self, ui, rect, row * n + i, it);
                }
            }
            ui.allocate_space(vec2(ui.available_width(), ch));
            ui.add_space(16.0);
        }
    }

    pub(crate) fn track_cards(&mut self, ui: &mut Ui, key: &str, tracks: &[Track]) {
        let all = tracks.to_vec();
        let cur = self.cur_uri();
        self.shelf(ui, tracks, |s, ui, rect, i, t| {
            let here = cur.as_deref() == Some(t.uri.as_str());
            let id = Id::unique(("tcard", key, i));
            let r = s.card(ui, rect, id, t.image(300).as_deref(), false, &t.name, &t.artist_line(), None);
            let a = rect.width();
            let c = pos2(rect.left() + a - 26.0, rect.top() + a - 26.0);
            let playing = here && s.pb.playing;
            if (hover_ok(ui) && ui.rect_contains_pointer(rect)) || playing {
                if play_dot(ui, c, 40.0, playing, id.with("p")).clicked() {
                    s.acts.push(if here {
                        Act::Cmd(Cmd::TogglePause)
                    } else {
                        Act::Play { key: key.into(), tracks: all.clone(), index: i }
                    });
                    return;
                }
            }
            if r.clicked() {
                if let Some(al) = t.album.as_ref().filter(|a| !a.id.is_empty()) {
                    s.acts.push(Act::Go(Route::Album(al.id.clone())));
                }
            }
            if r.double_clicked() {
                s.acts.push(Act::Play { key: key.into(), tracks: all.clone(), index: i });
            }
        });
    }

    pub(crate) fn artist_cards(&mut self, ui: &mut Ui, artists: &[Artist]) {
        self.shelf(ui, artists, |s, ui, rect, _i, a| {
            let key = format!("artist:{}", a.id);
            let here = s.is_ctx(&key);
            let img = model::pick_image(&a.images, 300);
            let r = s.card(
                ui,
                rect,
                Id::unique(("acard", &a.id)),
                img.as_deref(),
                false,
                &a.name,
                "Artist",
                Some((key, here)),
            );
            if r.clicked() {
                s.acts.push(Act::Go(Route::Artist(a.id.clone())));
            }
        });
    }

    pub(crate) fn album_cards(&mut self, ui: &mut Ui, albums: &[Album]) {
        self.shelf(ui, albums, |s, ui, rect, _i, al| {
            let key = format!("album:{}", al.id);
            let here = s.is_ctx(&key);
            let sub = format!(
                "{}{}{}",
                al.year(),
                if al.year().is_empty() { "" } else { " · " },
                al.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
            );
            let img = model::pick_image(&al.images, 300);
            let r = s.card(
                ui,
                rect,
                Id::unique(("alcard", &al.id)),
                img.as_deref(),
                false,
                &al.name,
                &sub,
                Some((key, here)),
            );
            if r.clicked() {
                s.acts.push(Act::Go(Route::Album(al.id.clone())));
            }
        });
    }

    pub(crate) fn playlist_cards(&mut self, ui: &mut Ui, pls: &[Playlist]) {
        self.shelf(ui, pls, |s, ui, rect, _i, pl| {
            let key = format!("playlist:{}", pl.id);
            let here = s.is_ctx(&key);
            let desc = model::clean_html(&pl.description);
            let sub = if desc.is_empty() { format!("By {}", pl.owner.display_name) } else { desc };
            let img = model::pick_image(&pl.images, 300);
            let r = s.card(
                ui,
                rect,
                Id::unique(("plcard", &pl.id)),
                img.as_deref(),
                false,
                &pl.name,
                &sub,
                Some((key, here)),
            );
            if r.clicked() {
                s.acts.push(Act::Go(Route::Playlist(pl.id.clone())));
            }
        });
    }
}

/// Arrows in a rail's heading, and the wheel moving it sideways. Returns how far it's scrolled.
/// `count` cards, of which `fit` are visible, are `step` apart.
fn rail_scroll(ui: &mut Ui, head: Rect, row: Rect, id: Id, (count, fit): (usize, usize), step: f32) -> f32 {
    let most = count.saturating_sub(fit) as f32 * step;
    let (mut x, mut to): (Spring, f32) = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    to = to.clamp(0.0, most);
    let mut page = 0.0;
    if most > 0.0 {
        for (k, dir) in [-1.0f32, 1.0].into_iter().enumerate() {
            let c = pos2(head.right() - 53.0 + k as f32 * 38.0, head.center().y);
            let on = if dir < 0.0 { to > 1.0 } else { to < most - 1.0 };
            let r = Rect::from_center_size(c, vec2(30.0, 30.0));
            let resp = ui.interact(r, id.with(k), if on { Sense::click() } else { Sense::hover() });
            let hot = on && resp.hovered();
            ui.painter().circle_filled(c, 15.0, if hot { ACTIVE } else { RAISED });
            let col = if hot {
                TEXT
            } else if on {
                DIM
            } else {
                DIMMER.gamma_multiply(0.5)
            };
            let tip = c + vec2(2.5 * dir, 0.0);
            let arm = vec2(-5.0 * dir, 5.0);
            ui.painter().line(vec![tip + arm, tip, tip + vec2(arm.x, -arm.y)], Stroke::new(1.6, col));
            if on && resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                page = dir;
            }
        }
    }
    if page != 0.0 {
        // By whole cards, keeping one from before in view.
        let by = fit.saturating_sub(1).max(1) as f32;
        to = (((to / step).round() + page * by) * step).clamp(0.0, most);
    }
    let wheel = if ui.rect_contains_pointer(row) { ui.input(|i| i.smooth_scroll_delta.x) } else { 0.0 };
    if wheel != 0.0 {
        to = (to - wheel).clamp(0.0, most);
        x = Spring::at(to);
    }
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    if x.pull(to, 220.0, 30.0, dt) {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, (x, to)));
    x.x.round()
}

#[derive(Clone, Copy)]
pub(crate) struct ListOpts {
    pub(crate) album: bool,
    pub(crate) art: bool,
    pub(crate) header: bool,
    pub(crate) numbers: bool,
    /// Songs can be moved and removed (a playlist the user may change).
    pub(crate) edit: bool,
}
