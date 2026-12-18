//! Small drawing helpers and widgets shared by the whole interface.

use crate::ui::*;

pub(crate) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub(crate) fn line_galley(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = crate::ui::bidi::job(text, font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_w.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

pub(crate) fn wrap_galley(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32, rows: usize) -> Arc<Galley> {
    if crate::ui::bidi::has_rtl(text) {
        // Wrap in reading order, then lay each row out in drawing order.
        let mut job = LayoutJob::default();
        for (i, row) in rtl_rows(ui, text, &font, max_w, rows).iter().enumerate() {
            if i > 0 {
                job.append("\n", 0.0, egui::TextFormat::simple(font.clone(), color));
            }
            crate::ui::bidi::push(&mut job, row, font.clone(), color);
        }
        return ui.painter().layout_job(job);
    }
    let mut job = LayoutJob::simple(text.to_owned(), font, color, max_w.max(8.0));
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

pub(crate) fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter().layout_job(crate::ui::bidi::job(text, font, TEXT)).size().x
}

/// Rows of right-to-left text, wrapped to `max_w`, each in drawing order.
pub(crate) fn rtl_rows(ui: &Ui, text: &str, font: &FontId, max_w: f32, rows: usize) -> Vec<String> {
    crate::ui::bidi::rows(text, max_w, rows.max(1), |s| {
        ui.painter().layout_job(crate::ui::bidi::job(s, font.clone(), TEXT)).size().x
    })
}

/// Largest of a few heading sizes at which `text` fits on one line.
pub(crate) fn fit_title(ui: &Ui, text: &str, max_w: f32, start: f32) -> f32 {
    let mut s = start;
    while s > 24.0 && text_width(ui, text, heavy(s)) > max_w {
        s -= 8.0;
    }
    s
}

/// Small icon button drawn over a list row.
pub(crate) fn row_icon(ui: &mut Ui, c: Pos2, glyph: &str, id: Id, tip: &str) -> Response {
    let r = Rect::from_center_size(c, vec2(24.0, 24.0));
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
    ui.painter().rect_filled(r, 5, if resp.hovered() { ACTIVE } else { HOVER });
    ui.painter().text(c, Align2::CENTER_CENTER, glyph, icon(10.0), if resp.hovered() { TEXT } else { DIM });
    resp
}

/// False while the wheel is moving content, so rows don't flash their hover colour as they
/// slide under a still cursor.
pub(crate) fn hover_ok(ui: &Ui) -> bool {
    !ui.ctx().data(|d| d.get_temp::<bool>(Id::unique("resona-scrolling")).unwrap_or(false))
}

/// Snap a rect to physical pixels so images are sampled 1:1.
pub(crate) fn snap(ui: &Ui, r: Rect) -> Rect {
    let ppp = ui.ctx().pixels_per_point();
    let f = |v: f32| (v * ppp).round() / ppp;
    Rect::from_min_max(pos2(f(r.min.x), f(r.min.y)), pos2(f(r.max.x), f(r.max.y)))
}

/// Texture for `url` scaled for drawing `points` wide, plus a 0..1 fade-in factor: art that
/// was still loading when first asked for fades in instead of popping.
pub(crate) fn art_texture(ui: &Ui, url: &str, points: f32) -> Option<(egui::load::SizedTexture, f32)> {
    let ctx = ui.ctx();
    let uri = crate::art::art_uri(url, points * ctx.pixels_per_point());
    crate::art::touch(&uri);
    let key = Id::unique(("art-fade", &uri));
    match ctx.try_load_texture(&uri, egui::TextureOptions::LINEAR, egui::SizeHint::default()) {
        Ok(egui::load::TexturePoll::Ready { texture }) => {
            let now = ctx.input(|i| i.time);
            let a = match ctx.data(|d| d.get_temp::<f64>(key)) {
                Some(t) if t < 0.0 => {
                    ctx.data_mut(|d| d.insert_temp(key, now));
                    0.0
                }
                Some(t) => ((now - t) / 0.2).clamp(0.0, 1.0) as f32,
                None => 1.0,
            };
            if a < 1.0 {
                ctx.request_repaint();
            }
            Some((texture, a * a * (3.0 - 2.0 * a)))
        }
        Ok(_) => {
            ctx.data_mut(|d| {
                if d.get_temp::<f64>(key).is_none() {
                    d.insert_temp(key, -1.0f64);
                }
            });
            None
        }
        Err(_) => None,
    }
}

/// Start loading art that's about to scroll into view.
pub(crate) fn prefetch(ui: &Ui, url: &str, points: f32) {
    let _ = art_texture(ui, url, points);
}

/// UV rect that crops a texture to fill `rect` (like CSS object-fit: cover).
pub(crate) fn cover_uv(size: Vec2, rect: Rect) -> Rect {
    let ta = size.x / size.y.max(1.0);
    let ra = rect.width() / rect.height().max(1.0);
    if ta > ra {
        let w = ra / ta;
        Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = ta / ra;
        Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
    }
}

pub(crate) fn paint_texture(ui: &Ui, rect: Rect, tex: egui::load::SizedTexture, r: u8, alpha: f32) {
    egui::Image::from_texture(tex)
        .corner_radius(r)
        .uv(cover_uv(tex.size, rect))
        .tint(Color32::from_white_alpha((alpha * 255.0).round() as u8))
        .paint_at(ui, rect);
}

/// Cover art with a placeholder underneath while it loads.
pub(crate) fn art(ui: &Ui, rect: Rect, url: Option<&str>, r: u8, glyph: &str) {
    art_for(ui, rect, url, r, glyph, rect.width());
}

/// Like `art`, for a rect that grows and shrinks: the picture is loaded once, for `points` wide.
pub(crate) fn art_for(ui: &Ui, rect: Rect, url: Option<&str>, r: u8, glyph: &str, points: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let rect = if points == rect.width() { snap(ui, rect) } else { rect };
    let tex = url.and_then(|u| art_texture(ui, u, points));
    let alpha = tex.as_ref().map(|t| t.1).unwrap_or(0.0);
    if alpha < 1.0 {
        ui.painter().rect_filled(rect, r, RAISED);
        if !glyph.is_empty() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                glyph,
                icon((rect.height() * 0.3).max(10.0)),
                DIMMER,
            );
        }
    }
    if let Some((t, a)) = tex {
        paint_texture(ui, rect, t, r, a);
    }
}

/// Just the image, nothing while it loads.
pub(crate) fn art_image(ui: &Ui, rect: Rect, url: &str, r: u8) {
    let rect = snap(ui, rect);
    if let Some((t, a)) = art_texture(ui, url, rect.width()) {
        paint_texture(ui, rect, t, r, a);
    }
}

/// Large artwork that melts into the background on every side but mostly to the left,
/// where the header text sits.
pub(crate) fn hero_art(ui: &Ui, rect: Rect, url: Option<&str>, bg: Color32) {
    let Some(u) = url else { return };
    if !ui.is_rect_visible(rect) {
        return;
    }
    let rect = snap(ui, rect);
    let Some((t, a)) = art_texture(ui, u, rect.width()) else { return };
    let p = ui.painter();
    p.image(t.id, rect, cover_uv(t.size, rect), Color32::from_white_alpha((a * 255.0).round() as u8));
    let (w, h) = (rect.width(), rect.height());
    fade(p, Rect::from_min_max(rect.min, pos2(rect.left() + w * 0.62, rect.bottom())), bg, true, false);
    fade(p, Rect::from_min_max(pos2(rect.left(), rect.bottom() - h * 0.42), rect.max), bg, false, true);
    fade(p, Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + h * 0.14)), bg, false, false);
    fade(p, Rect::from_min_max(pos2(rect.right() - w * 0.14, rect.top()), rect.max), bg, true, true);
}

/// Eased fade between `bg` and transparent across `r`. `horizontal` fades along x;
/// `solid_at_end` puts the solid colour on the right (or bottom) edge.
pub(crate) fn fade(p: &Painter, r: Rect, bg: Color32, horizontal: bool, solid_at_end: bool) {
    let steps = 16u32;
    let mut m = egui::Mesh::default();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let k = if solid_at_end { t } else { 1.0 - t };
        let c = bg.gamma_multiply(k * k * (3.0 - 2.0 * k));
        let (a, b) = if horizontal {
            let x = egui::lerp(r.left()..=r.right(), t);
            (pos2(x, r.top()), pos2(x, r.bottom()))
        } else {
            let y = egui::lerp(r.top()..=r.bottom(), t);
            (pos2(r.left(), y), pos2(r.right(), y))
        };
        m.colored_vertex(a, c);
        m.colored_vertex(b, c);
        if i > 0 {
            let n = i * 2;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(m);
}

pub(crate) fn spaced(ui: &Ui, text: &str, font: FontId, col: Color32, spacing: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat { font_id: font, color: col, extra_letter_spacing: spacing, ..Default::default() },
    );
    ui.painter().layout_job(job)
}

/// Small letter-spaced label above a page title ("PLAYLIST", "ARTIST").
pub(crate) fn overline(ui: &Ui, pos: Pos2, text: &str) {
    let g = spaced(ui, text, semi(12.0), ACCENT_HOT, 1.8);
    ui.painter().galley(pos, g, ACCENT_HOT);
}

/// Big one-line title that shrinks to fit; returns the height it used.
pub(crate) fn hero_title(ui: &Ui, pos: Pos2, text: &str, max_w: f32, start: f32) -> f32 {
    let fs = fit_title(ui, text, max_w, start);
    let g = line_galley(ui, text, heavy(fs), TEXT, max_w);
    let h = g.size().y;
    ui.painter().galley(pos2(pos.x - fs * 0.03, pos.y), g, TEXT);
    h + 4.0
}

pub(crate) fn small_label(ui: &mut Ui, t: &str) {
    let g = spaced(ui, t, semi(10.5), DIMMER, 1.6);
    let w = menu_row_width(ui, g.size().x + 20.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, DIMMER);
}

pub(crate) fn square_btn(ui: &mut Ui, glyph: &str, size: f32, active: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
    ui.painter().rect_filled(rect, R_CARD, if resp.hovered() { HOVER } else { RAISED });
    let col = if active {
        ACCENT_HOT
    } else if resp.hovered() {
        TEXT
    } else {
        DIM
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon(15.0), col);
    resp
}

/// The big rounded accent button ("Listen Now", "Play").
pub(crate) fn accent_pill(ui: &mut Ui, rect: Rect, label: &str, id: Id) -> Response {
    let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let fill = if resp.hovered() { ACCENT_HOT } else { ACCENT };
    ui.painter().rect_filled(rect, CornerRadius::same((rect.height() / 2.0) as u8), fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, semi(14.0), ON_ACCENT);
    resp
}

/// A pill with an outline instead of a fill, for a secondary action beside `accent_pill`.
pub(crate) fn ghost_pill(ui: &mut Ui, rect: Rect, label: &str, id: Id) -> Response {
    let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let ring = if resp.hovered() { ACCENT_HOT } else { Color32::from_rgb(0x8A, 0x8A, 0x98) };
    let r = CornerRadius::same((rect.height() / 2.0) as u8);
    ui.painter().rect_stroke(rect.shrink(0.75), r, Stroke::new(1.5, ring), egui::StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semi(14.0),
        if resp.hovered() { ACCENT_HOT } else { TEXT },
    );
    resp
}

/// A row of rounded tabs; returns the index clicked.
pub(crate) fn chip_row(ui: &mut Ui, labels: &[&str], selected: usize, salt: &str) -> Option<usize> {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let mut x = bar.left();
    let mut out = None;
    for (i, label) in labels.iter().enumerate() {
        let g = ui.painter().layout_no_wrap((*label).into(), semi(13.0), TEXT);
        let r = Rect::from_min_size(pos2(x, bar.top() + 1.0), vec2(g.size().x + 28.0, 32.0));
        let resp = ui.interact(r, Id::unique((salt, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let fill = if i == selected {
            ACCENT
        } else if resp.hovered() {
            HOVER
        } else {
            RAISED
        };
        ui.painter().rect_filled(r, 16, fill);
        ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
        if resp.clicked() && i != selected {
            out = Some(i);
        }
        x = r.right() + 8.0;
    }
    out
}

/// Round outlined icon button next to the pill (heart, shuffle).
pub(crate) fn outline_circle(ui: &mut Ui, c: Pos2, r: f32, glyph: &str, active: bool, id: Id, tip: &str) -> Response {
    let rect = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
    let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
    let ring = if resp.hovered() || active { ACCENT_HOT } else { Color32::from_rgb(0x8A, 0x8A, 0x98) };
    ui.painter().circle_stroke(c, r - 1.0, Stroke::new(1.5, ring));
    let col = if active || resp.hovered() { ACCENT_HOT } else { TEXT };
    ui.painter().text(c, Align2::CENTER_CENTER, glyph, icon(r * 0.62), col);
    resp
}

/// Paint a titled panel into `rect`; returns the content area under the title.
pub(crate) fn panel_box(ui: &Ui, rect: Rect, title: &str) -> Rect {
    ui.painter().rect_filled(rect, R_PANEL, PANEL);
    ui.painter().text(rect.min + vec2(18.0, 25.0), Align2::LEFT_CENTER, title, semi(15.0), TEXT);
    Rect::from_min_max(rect.min + vec2(18.0, 50.0), rect.max - vec2(18.0, 12.0))
}

pub(crate) fn liked_art(p: &Painter, rect: Rect, r: u8) {
    p.rect_filled(rect, r, ACCENT);
    p.text(rect.center(), Align2::CENTER_CENTER, ic::HEART_FILL, icon(rect.height() * 0.38), ON_ACCENT);
}

pub(crate) fn play_glyph(p: &Painter, c: Pos2, s: f32, playing: bool, col: Color32) {
    if playing {
        let bw = s * 0.32;
        let gap = s * 0.3;
        for dx in [-(gap / 2.0 + bw / 2.0), gap / 2.0 + bw / 2.0] {
            p.rect_filled(Rect::from_center_size(c + vec2(dx, 0.0), vec2(bw, s * 1.1)), 1.5, col);
        }
    } else {
        let pts = vec![c + vec2(-s * 0.38, -s * 0.58), c + vec2(-s * 0.38, s * 0.58), c + vec2(s * 0.62, 0.0)];
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    }
}

pub(crate) fn spinner(p: &Painter, c: Pos2, r: f32, t: f64, col: Color32) {
    let start = (t * 6.0) as f32;
    let pts: Vec<Pos2> = (0..=20)
        .map(|i| {
            let a = start + i as f32 / 20.0 * std::f32::consts::PI * 1.4;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0, col)));
}

pub(crate) fn eq_bars(p: &Painter, c: Pos2, t: f64) {
    for (i, ph) in [0.0f64, 1.7, 3.1].iter().enumerate() {
        let h = 4.0 + 8.0 * (((t * 7.0 + ph).sin() * 0.5 + 0.5) as f32);
        let x = c.x - 5.0 + i as f32 * 5.0;
        p.rect_filled(Rect::from_min_max(pos2(x - 1.5, c.y + 6.0 - h), pos2(x + 1.5, c.y + 6.0)), 1.0, ACCENT);
    }
}

/// Accent play/pause disc, used on hover over cards and tiles.
pub(crate) fn play_dot(ui: &mut Ui, c: Pos2, d: f32, playing: bool, id: Id) -> Response {
    let rect = Rect::from_center_size(c, vec2(d, d));
    let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let r = if resp.hovered() { d / 2.0 + 1.0 } else { d / 2.0 };
    ui.painter().circle_filled(c, r, if resp.hovered() { ACCENT_HOT } else { ACCENT });
    play_glyph(ui.painter(), c, d * 0.3, playing, ON_ACCENT);
    resp
}

/// Width for a menu row: just its content while egui measures the menu (its sizing pass),
/// then the menu's full width, so every row's highlight lines up.
pub(crate) fn menu_row_width(ui: &Ui, content: f32) -> f32 {
    if ui.is_sizing_pass() { content } else { ui.available_width().max(content) }
}

pub(crate) fn menu_item(ui: &mut Ui, glyph: &str, label: &str) -> Response {
    let g = line_galley(ui, label, body(13.5), TEXT, 240.0);
    let w = menu_row_width(ui, 36.0 + g.size().x + 18.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4, HOVER);
    }
    ui.painter().text(
        pos2(rect.left() + 17.0, rect.center().y),
        Align2::CENTER_CENTER,
        glyph,
        icon(13.0),
        if resp.hovered() { TEXT } else { DIM },
    );
    ui.painter().galley(pos2(rect.left() + 36.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    resp
}

/// A menu row that opens another menu beside it.
pub(crate) fn sub_menu(ui: &mut Ui, glyph: &str, label: &str, add: impl FnOnce(&mut Ui)) {
    let resp = menu_item(ui, glyph, label);
    let open = egui::containers::menu::SubMenu::new().show(ui, &resp, add).is_some();
    let arrow = Rect::from_center_size(resp.rect.right_center() - vec2(10.0, 0.0), vec2(12.0, 14.0));
    let col = if open { TEXT } else { DIM };
    ui.painter().add(egui::containers::menu::SubMenuButton::arrow_shape(arrow, col));
}

/// Two columns of dots: the handle of a row that can be dragged.
pub(crate) fn drag_dots(p: &Painter, c: Pos2, col: Color32) {
    for dx in [-3.0, 3.0] {
        for dy in [-6.0, 0.0, 6.0] {
            p.circle_filled(c + vec2(dx, dy), 1.6, col);
        }
    }
}

/// Rounded pill text field with a search glyph.
pub(crate) fn search_field(ui: &mut Ui, text: &mut String, hint: &str, w: f32, h: f32, focus: bool) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    let id = Id::unique(("search_field", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, R_CARD, if focused || hovered { HOVER } else { RAISED });
    let ring = if focused { ACCENT } else { LINE_STRONG };
    ui.painter().rect_stroke(rect, R_CARD, Stroke::new(1.0, ring), egui::StrokeKind::Inside);
    ui.painter().text(
        pos2(rect.left() + h / 2.0, rect.center().y),
        Align2::CENTER_CENTER,
        ic::SEARCH,
        icon(h * 0.34),
        DIM,
    );
    let inner = Rect::from_min_max(pos2(rect.left() + h, rect.top()), pos2(rect.right() - 12.0, rect.bottom()));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(egui::RichText::new(hint).color(DIMMER))
        .frame(Frame::NONE)
        .font(body(if h > 34.0 { 14.5 } else { 13.0 }))
        .text_color(TEXT)
        .align(Align2::LEFT_CENTER)
        .desired_width(inner.width());
    let resp = ui.put(inner, edit);
    if focus {
        resp.request_focus();
    }
    resp
}
