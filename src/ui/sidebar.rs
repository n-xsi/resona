//! The left sidebar: navigation, the library list (filters, sorting, pins) and its collapsed rail.

use crate::ui::*;

impl App {
    pub(crate) fn side_w(&self) -> f32 {
        if self.folded() { SIDEBAR_RAIL } else { SIDEBAR_W }
    }

    /// Whether the sidebar is its rail: the user folded it, or the window is too narrow for it.
    pub(crate) fn folded(&self) -> bool {
        self.side.collapsed || self.fit != Fit::Full
    }

    /// Everything in the library (Liked Songs, playlists, saved albums, followed artists).
    pub(crate) fn lib_items(&self) -> Vec<LibItem> {
        let mut out = Vec::new();
        let me = self.me.as_ref().map(|m| m.display_name.clone()).unwrap_or_default();
        out.push(LibItem {
            key: "liked".into(),
            title: "Liked Songs".into(),
            kind: LibKind::Playlist,
            sub: "Playlist · Your likes".into(),
            creator: me,
            image: None,
            order: 0,
        });
        for pl in &self.library {
            let owner = pl.owner.display_name.clone();
            out.push(LibItem {
                key: format!("playlist:{}", pl.id),
                title: pl.name.clone(),
                kind: LibKind::Playlist,
                sub: if owner.is_empty() { "Playlist".into() } else { format!("Playlist · {owner}") },
                creator: owner,
                image: model::pick_image(&pl.images, 64),
                order: out.len(),
            });
        }
        for al in &self.library_more.albums {
            let by = al.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
            out.push(LibItem {
                key: format!("album:{}", al.id),
                title: al.name.clone(),
                kind: LibKind::Album,
                sub: format!("Album · {by}"),
                creator: by,
                image: model::pick_image(&al.images, 64),
                order: out.len(),
            });
        }
        for ar in &self.library_more.artists {
            out.push(LibItem {
                key: format!("artist:{}", ar.id),
                title: ar.name.clone(),
                kind: LibKind::Artist,
                sub: "Artist".into(),
                creator: ar.name.clone(),
                image: model::pick_image(&ar.images, 64),
                order: out.len(),
            });
        }
        out
    }

    /// The library as the sidebar shows it: filtered, sorted, Liked Songs and pins on top.
    pub(crate) fn shown_items(&self) -> Vec<LibItem> {
        self.sorted_items(self.side.kind, &self.lib_filter)
    }

    /// Library entries of `kind` (all if none) matching `q`, in the chosen order.
    pub(crate) fn sorted_items(&self, kind: Option<LibKind>, q: &str) -> Vec<LibItem> {
        let q = q.trim().to_lowercase();
        let mut items: Vec<LibItem> = self
            .lib_items()
            .into_iter()
            .filter(|it| kind.is_none_or(|k| k == it.kind))
            .filter(|it| q.is_empty() || it.title.to_lowercase().contains(&q) || it.sub.to_lowercase().contains(&q))
            .collect();
        let jump: Vec<&str> =
            self.home.as_ref().map(|h| h.jump.iter().map(|s| s.key.as_str()).collect()).unwrap_or_default();
        let rank = |it: &LibItem| -> usize {
            if let Some(p) = self.side.recent.iter().position(|k| *k == it.key) {
                p
            } else if let Some(p) = jump.iter().position(|k| *k == it.key) {
                500 + p
            } else {
                1000 + it.order
            }
        };
        match self.side.sort {
            LibSort::Recent => items.sort_by_key(|it| rank(it)),
            LibSort::Alpha => items.sort_by_key(|it| it.title.to_lowercase()),
            LibSort::Creator => items.sort_by_key(|it| (it.creator.to_lowercase(), it.title.to_lowercase())),
        }
        let top = |it: &LibItem| {
            if it.key == "liked" {
                0
            } else if self.side.pins.contains(&it.key) {
                1
            } else {
                2
            }
        };
        items.sort_by_key(|it| top(it));
        items
    }

    pub(crate) fn side_nav(&mut self, i: usize) {
        match i {
            0 => {
                self.be.send(Cmd::Home);
                self.acts.push(Act::Go(Route::Home));
            }
            1 => {
                self.search_focus = true;
                self.acts.push(Act::Go(Route::Search));
            }
            2 => self.acts.push(Act::Go(Route::Library)),
            3 => self.acts.push(Act::Go(Route::Local)),
            _ => self.acts.push(Act::Go(Route::History)),
        }
    }

    pub(crate) fn nav_selected(&self, i: usize) -> bool {
        match i {
            0 => self.route == Route::Home,
            1 => self.route == Route::Search,
            2 => self.route == Route::Library,
            3 => self.route == Route::Local,
            _ => self.route == Route::History,
        }
    }

    pub(crate) fn set_collapsed(&mut self, on: bool) {
        self.side.collapsed = on;
        self.side.save();
    }

    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        // Remember what was played lately, for the "Recents" order.
        if let Some(c) = self.pb.context.clone() {
            if self.side.recent.first() != Some(&c) {
                self.side.recent.retain(|k| *k != c);
                self.side.recent.insert(0, c);
                self.side.recent.truncate(200);
                self.side.save();
            }
        }
        if !self.local_requested {
            self.local_requested = true;
            self.scan_local();
        }
        self.poll_folder_pick();
        if self.folded() {
            return self.sidebar_rail(ui);
        }
        let full = ui.max_rect();
        ui.add_space(10.0);
        for (i, (glyph, label)) in NAV.iter().enumerate() {
            if i == 2 {
                ui.add_space(10.0);
                side_label(ui, "YOUR MUSIC");
            }
            let playing = i == 3 && self.is_ctx("local") && self.pb.playing;
            if side_row(ui, glyph, label, self.nav_selected(i), playing).clicked() {
                self.side_nav(i);
            }
        }

        // "Your Library" with its tools.
        ui.add_space(14.0);
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        ui.painter().hline(hr.left() + 20.0..=hr.right() - 20.0, hr.top() - 6.0, Stroke::new(1.0, LINE));
        let cy = hr.center().y + 2.0;
        ui.painter().text(pos2(hr.left() + 22.0, cy), Align2::LEFT_CENTER, "Your Library", heavy(15.0), TEXT);
        let mut x = hr.right() - 28.0;
        if tool_btn(ui, pos2(x, cy), ic::PANE_CLOSE, false, "Collapse sidebar (Ctrl+B)", "side-collapse").clicked() {
            self.set_collapsed(true);
        }
        x -= 30.0;
        let (vg, vt) =
            if self.side.compact { (ic::VIEW_COVERS, "Show covers") } else { (ic::VIEW_COMPACT, "Compact list") };
        if tool_btn(ui, pos2(x, cy), vg, false, vt, "side-view").clicked() {
            self.side.compact = !self.side.compact;
            self.side.save();
        }
        x -= 30.0;
        let sort_tip = format!("Sort: {}", self.side.sort.label());
        let sort = tool_btn(ui, pos2(x, cy), ic::SORT, self.side.sort != LibSort::Recent, &sort_tip, "side-sort");
        egui::Popup::menu(&sort).show(|ui| {
            small_label(ui, "SORT BY");
            for s in [LibSort::Recent, LibSort::Alpha, LibSort::Creator] {
                let g = if self.side.sort == s { ic::CHECK } else { "" };
                if menu_item(ui, g, s.label()).clicked() {
                    self.side.sort = s;
                    self.side.save();
                    ui.close();
                }
            }
        });
        x -= 30.0;
        let filtering = self.lib_search || !self.lib_filter.is_empty();
        if tool_btn(ui, pos2(x, cy), ic::FILTER, filtering, "Filter library", "side-filter").clicked() {
            if filtering {
                self.lib_search = false;
                self.lib_filter.clear();
            } else {
                self.lib_search = true;
                self.lib_focus = true;
            }
        }

        // Kind chips.
        ui.add_space(6.0);
        let (cr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        let mut x = cr.left() + 20.0;
        for (k, label) in [(LibKind::Playlist, "Playlists"), (LibKind::Album, "Albums"), (LibKind::Artist, "Artists")] {
            let on = self.side.kind == Some(k);
            let g = ui.painter().layout_no_wrap(label.into(), semi(12.5), if on { ON_ACCENT } else { TEXT });
            let r = Rect::from_min_size(pos2(x, cr.top()), vec2(g.size().x + 24.0, 28.0));
            let resp = ui
                .interact(r, Id::unique(("side-chip", label)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let bg = if on {
                ACCENT
            } else if resp.hovered() {
                HOVER
            } else {
                RAISED
            };
            ui.painter().rect_filled(r, 14, bg);
            ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
            if resp.clicked() {
                self.side.kind = if on { None } else { Some(k) };
                self.side.save();
            }
            x = r.right() + 8.0;
        }

        if self.lib_search || !self.lib_filter.is_empty() {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                let w = ui.available_width() - 16.0;
                let focus = std::mem::take(&mut self.lib_focus);
                let r = search_field(ui, &mut self.lib_filter, "Filter library", w, 32.0, focus);
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.lib_filter.clear();
                    self.lib_search = false;
                }
            });
        }

        ui.add_space(8.0);
        let card_h = 86.0;
        let list_h = (full.bottom() - ui.cursor().top() - card_h - 30.0).max(40.0);
        let items = self.shown_items();
        egui::ScrollArea::vertical().id_salt("library").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            if !self.library_loaded {
                side_note(ui, "Loading…");
            } else if items.is_empty() {
                side_note(ui, if self.lib_filter.trim().is_empty() { "Nothing here yet." } else { "Nothing matches." });
            }
            for it in &items {
                let pinned = self.side.pins.contains(&it.key);
                let sel = Route::from_key(&it.key).is_some_and(|r| r == self.route);
                let on = self.is_ctx(&it.key);
                let resp = lib_item_row(ui, it, self.side.compact, sel, on, on && self.pb.playing, pinned);
                self.lib_item_clicks(ui, &resp, it, pinned);
            }
            ui.add_space(8.0);
        });

        let card = Rect::from_min_size(
            pos2(full.left() + 18.0, full.bottom() - card_h - 18.0),
            vec2(full.width() - 36.0, card_h),
        );
        self.device_card(ui, card);
    }

    /// Clicks on a library entry: open, double-click to play, right-click for more.
    pub(crate) fn lib_item_clicks(&mut self, _ui: &Ui, resp: &Response, it: &LibItem, pinned: bool) {
        if resp.clicked() {
            if let Some(r) = Route::from_key(&it.key) {
                self.acts.push(Act::Go(r));
            }
        }
        if resp.double_clicked() {
            self.acts.push(Act::PlayKey(it.key.clone()));
        }
        resp.context_menu(|ui| {
            if menu_item(ui, ic::PLAY, "Play").clicked() {
                self.acts.push(Act::PlayKey(it.key.clone()));
                ui.close();
            }
            if menu_item(ui, ic::SHUFFLE, "Shuffle play").clicked() {
                self.acts.push(Act::Cmd(Cmd::Shuffle(true)));
                self.acts.push(Act::PlayKey(it.key.clone()));
                ui.close();
            }
            if it.key != "liked" {
                let (g, l) = if pinned { (ic::UNPIN, "Unpin") } else { (ic::PIN, "Pin to top") };
                if menu_item(ui, g, l).clicked() {
                    if pinned {
                        self.side.pins.retain(|k| *k != it.key);
                    } else {
                        self.side.pins.push(it.key.clone());
                    }
                    self.side.save();
                    ui.close();
                }
            }
            if menu_item(ui, ic::COPY, "Copy link").clicked() {
                let link = match it.key.split_once(':') {
                    Some((k, id)) => format!("https://open.spotify.com/{k}/{id}"),
                    None => "https://open.spotify.com/collection/tracks".into(),
                };
                ui.ctx().copy_text(link);
                self.toasts.push(("Link copied".into(), Instant::now()));
                ui.close();
            }
        });
    }

    /// The collapsed sidebar: icons and covers only.
    pub(crate) fn sidebar_rail(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.add_space(10.0);
        for (i, (glyph, label)) in NAV.iter().enumerate() {
            if rail_btn(ui, glyph, self.nav_selected(i), label).clicked() {
                self.side_nav(i);
            }
        }
        // No room to expand it in a narrow window (the Library page has everything).
        if self.fit == Fit::Full && rail_btn(ui, ic::PANE_OPEN, false, "Expand sidebar (Ctrl+B)").clicked() {
            self.set_collapsed(false);
        }
        ui.add_space(6.0);
        let y = ui.cursor().top();
        ui.painter().hline(full.left() + 18.0..=full.right() - 18.0, y, Stroke::new(1.0, LINE));
        ui.add_space(8.0);

        let foot = 64.0;
        let list_h = (full.bottom() - ui.cursor().top() - foot).max(40.0);
        let items = self.shown_items();
        egui::ScrollArea::vertical()
            .id_salt("library-rail")
            .max_height(list_h)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                for it in &items {
                    let pinned = self.side.pins.contains(&it.key);
                    let sel = Route::from_key(&it.key).is_some_and(|r| r == self.route);
                    let on = self.is_ctx(&it.key);
                    let resp = rail_tile(ui, it, sel, on && self.pb.playing);
                    let resp = resp.on_hover_text(format!("{}\n{}", it.title, it.sub));
                    self.lib_item_clicks(ui, &resp, it, pinned);
                }
                ui.add_space(8.0);
            });

        // Player status, as a dot on the device icon. While another device has the music, its
        // icon, and a click moves the music here.
        let (_, col) = device_status(&self.engine.state, self.playing_where());
        let other = self.other_device();
        let r = Rect::from_center_size(pos2(full.center().x, full.bottom() - 36.0), vec2(44.0, 44.0));
        let tip = match &other {
            Some(name) => format!("Playing on {name}. Click to play on this PC."),
            None => engine_help(&self.engine.state),
        };
        let resp = ui
            .interact(r, Id::unique("rail-device"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tip);
        ui.painter().rect_filled(r, R_CARD, if resp.hovered() { HOVER } else { RAISED });
        match &other {
            Some(_) => {
                let kind = self.pb.remote.as_ref().map_or("", |d| d.kind.as_str());
                paint_device(ui.painter(), r.center(), 16.0, kind, TEXT);
            }
            None => {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::PC, icon(15.0), TEXT);
            }
        }
        ui.painter().circle_filled(r.right_top() + vec2(-8.0, 8.0), 4.0, col);
        if resp.clicked() {
            self.acts.push(if other.is_some() { Act::Cmd(Cmd::PlayHere) } else { Act::Go(Route::Settings) });
        }
    }

    /// "Now playing on" card at the bottom of the sidebar; doubles as the player's status.
    pub(crate) fn device_card(&mut self, ui: &mut Ui, rect: Rect) {
        if let Some(name) = self.other_device() {
            return self.other_device_card(ui, rect, &name);
        }
        let (status, col) = device_status(&self.engine.state, self.playing_where());
        let resp = ui
            .interact(rect, Id::unique("device-card"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(engine_help(&self.engine.state));
        let p = ui.painter();
        p.rect_filled(rect, R_CARD, if resp.hovered() { HOVER } else { RAISED });
        let ir = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(34.0, 34.0));
        p.rect_filled(ir, 6, PANEL);
        p.text(ir.center(), Align2::CENTER_CENTER, ic::PC, icon(15.0), TEXT);
        p.text(pos2(ir.right() + 10.0, ir.center().y - 8.0), Align2::LEFT_CENTER, "This PC", semi(13.0), TEXT);
        p.text(pos2(ir.right() + 10.0, ir.center().y + 9.0), Align2::LEFT_CENTER, "Resona", body(11.5), DIM);
        let sep = ir.bottom() + 10.0;
        p.hline(rect.left() + 10.0..=rect.right() - 10.0, sep, Stroke::new(1.0, LINE_STRONG));
        let cy = (sep + rect.bottom()) / 2.0;
        p.circle_filled(pos2(rect.left() + 17.0, cy), 3.5, col);
        let g = line_galley(ui, status, body(12.0), DIM, rect.width() - 40.0);
        ui.painter().galley(pos2(rect.left() + 28.0, cy - g.size().y / 2.0), g, DIM);
        if resp.clicked() {
            self.acts.push(Act::Go(Route::Settings));
        }
    }

    /// The device card while another device has the music: which one, and a way to bring the
    /// music to this PC.
    fn other_device_card(&mut self, ui: &mut Ui, rect: Rect, name: &str) {
        let p = ui.painter();
        p.rect_filled(rect, R_CARD, RAISED);
        let ir = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(34.0, 34.0));
        p.rect_filled(ir, 6, PANEL);
        let kind = self.pb.remote.as_ref().map_or("", |d| d.kind.as_str());
        paint_device(p, ir.center(), 16.0, kind, ACCENT_HOT);
        let w = rect.right() - ir.right() - 20.0;
        let g = line_galley(ui, name, semi(13.0), TEXT, w);
        ui.painter().galley(pos2(ir.right() + 10.0, ir.center().y - 8.0 - g.size().y / 2.0), g, TEXT);
        let state = if self.pb.playing { "Playing now" } else { "Paused" };
        ui.painter().text(pos2(ir.right() + 10.0, ir.center().y + 9.0), Align2::LEFT_CENTER, state, body(11.5), DIM);
        let sep = ir.bottom() + 10.0;
        ui.painter().hline(rect.left() + 10.0..=rect.right() - 10.0, sep, Stroke::new(1.0, LINE_STRONG));

        // The lower part is the button.
        let row = Rect::from_min_max(pos2(rect.left() + 4.0, sep + 3.0), pos2(rect.right() - 4.0, rect.bottom() - 4.0));
        let resp = ui
            .interact(row, Id::unique("play-here"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Move the music from {name} to Resona"));
        if resp.hovered() {
            ui.painter().rect_filled(row, 6, HOVER);
        }
        let col = if resp.hovered() { TEXT } else { ACCENT_HOT };
        let cy = row.center().y;
        ui.painter().text(pos2(rect.left() + 18.0, cy), Align2::CENTER_CENTER, ic::PC, icon(12.0), col);
        ui.painter().text(pos2(rect.left() + 30.0, cy), Align2::LEFT_CENTER, "Play on this PC", semi(12.5), col);
        if resp.clicked() {
            self.acts.push(Act::Cmd(Cmd::PlayHere));
        }
    }
}

pub(crate) const SIDEBAR_W: f32 = 272.0;

pub(crate) const SIDEBAR_RAIL: f32 = 76.0;

/// Sidebar menu entries (see `side_nav`).
pub(crate) const NAV: [(&str, &str); 5] = [
    (ic::HOME, "Home"),
    (ic::SEARCH, "Search"),
    (ic::LIBRARY, "Library"),
    (ic::FOLDER, "Local files"),
    (ic::CLOCK, "Recently played"),
];

#[derive(Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) enum LibSort {
    #[default]
    Recent,
    Alpha,
    Creator,
}

impl LibSort {
    pub(crate) fn label(self) -> &'static str {
        match self {
            LibSort::Recent => "Recents",
            LibSort::Alpha => "Alphabetical",
            LibSort::Creator => "Creator",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum LibKind {
    Playlist,
    Album,
    Artist,
}

/// Sidebar choices, kept between runs in the data folder.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct SidePrefs {
    pub(crate) collapsed: bool,
    pub(crate) compact: bool,
    pub(crate) sort: LibSort,
    pub(crate) kind: Option<LibKind>,
    /// Keys pinned to the top of the library.
    pub(crate) pins: Vec<String>,
    /// Keys of what was played, newest first (for "Recents").
    pub(crate) recent: Vec<String>,
    /// Folders searched for local music; none set means the Music folder.
    pub(crate) local_dirs: Option<Vec<String>>,
}

impl SidePrefs {
    pub(crate) fn path() -> std::path::PathBuf {
        config::data_dir().join("sidebar.json")
    }
    pub(crate) fn load() -> Self {
        std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub(crate) fn save(&self) {
        // Previews use sample data; never write it over the real choices.
        if std::env::var("RESONA_PREVIEW").is_ok() {
            return;
        }
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(Self::path(), b);
        }
    }
}

pub(crate) struct LibItem {
    pub(crate) key: String,
    pub(crate) title: String,
    pub(crate) kind: LibKind,
    pub(crate) sub: String,
    /// Owner or artist, for sorting by creator.
    pub(crate) creator: String,
    pub(crate) image: Option<String>,
    /// Position in the library as Spotify lists it.
    pub(crate) order: usize,
}

impl LibItem {
    pub(crate) fn glyph(&self) -> &'static str {
        match self.kind {
            _ if self.key == "liked" => ic::HEART,
            LibKind::Playlist => ic::LIST,
            LibKind::Album => ic::ALBUM,
            LibKind::Artist => ic::PERSON,
        }
    }
    pub(crate) fn art(&self, ui: &Ui, r: Rect) {
        if self.key == "liked" {
            liked_art(ui.painter(), r, 4);
        } else {
            let round = if self.kind == LibKind::Artist { (r.width() / 2.0) as u8 } else { 4 };
            art(ui, r, self.image.as_deref(), round, self.glyph());
        }
    }
}

pub(crate) fn side_note(ui: &mut Ui, t: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(26.0);
        ui.label(egui::RichText::new(t).font(body(13.0)).color(DIMMER));
    });
}

/// Small round icon button centred on `c`.
pub(crate) fn tool_btn(ui: &mut Ui, c: Pos2, glyph: &str, lit: bool, tip: &str, id: &str) -> Response {
    let r = Rect::from_center_size(c, vec2(28.0, 28.0));
    let resp =
        ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
    if resp.hovered() {
        ui.painter().rect_filled(r, 14, HOVER);
    }
    let col = if lit {
        ACCENT_HOT
    } else if resp.hovered() {
        TEXT
    } else {
        DIM
    };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(13.0), col);
    resp
}

/// One library entry: cover, title and kind, or a single compact line.
pub(crate) fn lib_item_row(
    ui: &mut Ui,
    it: &LibItem,
    compact: bool,
    selected: bool,
    ctx: bool,
    playing: bool,
    pinned: bool,
) -> Response {
    let h = if compact { 34.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let row =
        Rect::from_min_max(pos2(rect.left() + 10.0, rect.top() + 1.0), pos2(rect.right() - 10.0, rect.bottom() - 1.0));
    let hov = hover_ok(ui) && resp.hovered();
    if selected {
        ui.painter().rect_filled(row, 6, ACTIVE);
    } else if hov {
        ui.painter().rect_filled(row, 6, HOVER);
    }
    let cy = row.center().y;
    let tcol = if ctx { ACCENT_HOT } else { TEXT };
    let right = row.right() - if playing || pinned { 30.0 } else { 10.0 };
    if compact {
        ui.painter().text(
            pos2(row.left() + 20.0, cy),
            Align2::CENTER_CENTER,
            it.glyph(),
            icon(12.0),
            if ctx { ACCENT_HOT } else { DIM },
        );
        let tx = row.left() + 40.0;
        let g = line_galley(ui, &it.title, semi(13.0), tcol, right - tx);
        ui.painter().galley(pos2(tx, cy - g.size().y / 2.0), g, tcol);
    } else {
        let ar = Rect::from_min_size(pos2(row.left() + 8.0, cy - 20.0), vec2(40.0, 40.0));
        it.art(ui, ar);
        let tx = ar.right() + 11.0;
        let g = line_galley(ui, &it.title, semi(13.5), tcol, right - tx);
        ui.painter().galley(pos2(tx, cy - 18.0), g, tcol);
        let g = line_galley(ui, &it.sub, body(12.0), DIM, right - tx);
        ui.painter().galley(pos2(tx, cy + 1.0), g, DIM);
    }
    let gx = row.right() - 16.0;
    if playing {
        ui.painter().text(pos2(gx, cy), Align2::CENTER_CENTER, ic::VOL2, icon(12.0), ACCENT_HOT);
    } else if pinned {
        ui.painter().text(pos2(gx, cy), Align2::CENTER_CENTER, ic::PIN, icon(11.0), DIMMER);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Icon button of the collapsed sidebar.
pub(crate) fn rail_btn(ui: &mut Ui, glyph: &str, selected: bool, tip: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let r = Rect::from_center_size(rect.center(), vec2(46.0, 40.0));
    let resp = ui
        .interact(r, Id::unique(("rail", tip)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip);
    if selected {
        ui.painter().rect_filled(r, R_CARD, ACTIVE);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, R_CARD, HOVER);
    }
    let col = if selected {
        ACCENT_HOT
    } else if resp.hovered() {
        TEXT
    } else {
        SIDE_TEXT
    };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, icon(15.0), col);
    resp
}

/// Cover tile of the collapsed sidebar.
pub(crate) fn rail_tile(ui: &mut Ui, it: &LibItem, selected: bool, playing: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let r = Rect::from_center_size(rect.center(), vec2(46.0, 46.0));
    if selected || (hover_ok(ui) && resp.hovered()) {
        ui.painter().rect_filled(r.expand(4.0), R_CARD, if selected { ACTIVE } else { HOVER });
    }
    it.art(ui, r);
    if playing {
        let c = r.right_bottom() + vec2(-3.0, -3.0);
        ui.painter().circle_filled(c, 8.0, SIDEBAR);
        ui.painter().text(c, Align2::CENTER_CENTER, ic::VOL2, icon(9.0), ACCENT_HOT);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Sidebar text colour for rows that aren't selected.
pub(crate) const SIDE_TEXT: Color32 = Color32::from_rgb(0xC6, 0xC6, 0xD0);

pub(crate) fn side_label(ui: &mut Ui, t: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let g = spaced(ui, t, semi(11.0), DIMMER, 1.8);
    ui.painter().galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, DIMMER);
}

pub(crate) fn side_row(ui: &mut Ui, glyph: &str, label: &str, selected: bool, playing: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = hover_ok(ui) && resp.hovered();
    let col = if selected {
        ACCENT_HOT
    } else if hov {
        TEXT
    } else {
        SIDE_TEXT
    };
    let cy = rect.center().y;
    ui.painter().text(pos2(rect.left() + 33.0, cy), Align2::CENTER_CENTER, glyph, icon(13.0), col);
    let maxw = rect.width() - 64.0 - if playing { 22.0 } else { 0.0 };
    let g = line_galley(ui, label, semi(13.5), col, maxw);
    ui.painter().galley(pos2(rect.left() + 52.0, cy - g.size().y / 2.0), g, col);
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(rect.right() - 3.0, rect.top() + 4.0), pos2(rect.right(), rect.bottom() - 4.0)),
            1,
            ACCENT,
        );
    }
    if playing {
        ui.painter().text(pos2(rect.right() - 24.0, cy), Align2::CENTER_CENTER, ic::VOL2, icon(12.0), ACCENT_HOT);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
