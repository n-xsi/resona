//! The lyrics sheet: big lines that follow the song. The line being sung is sharp and bright, and
//! fills in word by word when the lyrics have times for words; the others dim and blur with their
//! distance from it. Used by the full-screen view and the Lyrics page.

use crate::spotify::{Lane, LyricLine, Word};
use crate::ui::*;

/// How much larger the current line is than the others.
const GROW: f32 = 1.08;
/// Where the current line sits, from the top of the sheet.
const PIN: f32 = 0.36;
/// A pause this long (ms) gets its own row, with dots counting it down.
const BREAK_MS: u64 = 5000;
/// Lines light up a little before they're sung, to have moved into place by then.
const LEAD_MS: u64 = 250;
/// The light's edge is this wide, in text sizes, and the wave that lifts the text this long.
const SOFT: f32 = 1.5;
const WAVE: f32 = 4.0;
/// After scrolling by hand, the sheet goes back to following the song after this many seconds.
const BROWSE_SECS: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Line(usize),
    Break { start: u64, end: u64 },
}

struct Row {
    kind: Kind,
    /// Top edge, in points from the sheet's top.
    y: Spring,
    /// Where it's heading, and when it may set off: lower rows follow a moment later.
    goal: f32,
    hold: f64,
    /// 0 = waiting or done, 1 = being sung.
    act: Spring,
    /// 0..1 while the pointer is on it.
    hover: f32,
    soft: Option<SoftText>,
    soft_back: Option<SoftText>,
}

/// The sheet's state between frames.
pub(crate) struct Sheet {
    /// What it was laid out for; anything else starts a new one.
    uri: String,
    serial: u64,
    width: f32,
    size: f32,
    ppp: f32,
    rows: Vec<Row>,
    cur: usize,
    /// When it was last drawn, and where the song was (see `tick`).
    at: f64,
    clock: f64,
    /// Moved by hand: how far, and until when.
    browse: f32,
    browse_until: f64,
}

/// The rows of a song: its lines, and the long pauses before them.
fn rows_of(lines: &[LyricLine]) -> Vec<Kind> {
    let mut out = Vec::new();
    let mut end = Some(0);
    for (i, l) in lines.iter().enumerate() {
        if let Some(e) = end.filter(|e| l.start >= e + BREAK_MS) {
            out.push(Kind::Break { start: e, end: l.start });
        }
        out.push(Kind::Line(i));
        // Without its end, there's no telling whether a pause follows.
        end = (l.end > l.start).then_some(l.end);
    }
    out
}

/// The row at `pos`: the last that has started.
fn row_at(rows: &[Row], lines: &[LyricLine], pos: u64) -> usize {
    let start = |k: &Kind| match k {
        Kind::Line(i) => lines[*i].start,
        Kind::Break { start, .. } => *start,
    };
    rows.iter().rposition(|r| start(&r.kind) <= pos).unwrap_or(0)
}

/// The clock the lyrics move by. The player reports its position now and then, a little off from
/// where it was expected: this one makes up for that by running slightly faster or slower, so
/// nothing on screen jumps. Returns the next time, `dt` seconds after `clock` (both in ms).
fn tick(clock: f64, target: f64, dt: f64, playing: bool) -> f64 {
    let step = if playing { dt * 1000.0 } else { 0.0 };
    let off = target - (clock + step);
    // Someone jumped to another part of the song.
    if off.abs() > 400.0 {
        return target;
    }
    clock + (step + off * (1.0 - (-dt * 3.0).exp())).clamp(step * 0.6, step * 1.6)
}

/// A moment in ms since the lane's first word, and how far the singing is by then, in points.
type Knot = (f32, f32);

/// How the singing moves along a lane: one smooth curve through the times of all its words, so
/// the light flows on from word to word instead of setting off and stopping at each.
struct Sweep {
    knots: Vec<Knot>,
    /// Speed at each knot.
    speed: Vec<f32>,
}

impl Sweep {
    /// Pauses between words shorter than this (ms) are passed over without stopping.
    const PAUSE: f32 = 280.0;

    /// `ends` is where each word ends, in points along the lane, for text of size `em`.
    fn new(words: &[Word], ends: &[f32], em: f32) -> Self {
        let first = words.first().map_or(0, |w| w.start);
        let at = |t: u64| t.saturating_sub(first) as f32;
        let total = ends.last().copied().unwrap_or(0.0);
        // It comes in from before the first word, and goes on past the last.
        let mut knots: Vec<Knot> = vec![(-300.0, -em * SOFT * 0.5), (0.0, 0.0)];
        for (k, (w, end)) in words.iter().zip(ends).enumerate() {
            let mut add = |t: f32, x: f32| {
                let last = knots[knots.len() - 1].0;
                knots.push((t.max(last + 20.0), x));
            };
            match words.get(k + 1) {
                Some(next) if at(next.start) - at(w.end) < Self::PAUSE => add(at(next.start), *end),
                Some(next) => {
                    add(at(w.end), *end);
                    add(at(next.start), *end);
                }
                None => {
                    add(at(w.end), total + em * SOFT * 0.4);
                    add(at(w.end) + 600.0, total + em * WAVE);
                }
            }
        }
        // Speeds that keep the curve from ever running backwards or past a knot.
        let slope = |i: usize| (knots[i + 1].1 - knots[i].1) / (knots[i + 1].0 - knots[i].0);
        let speed = (0..knots.len())
            .map(|i| {
                if i == 0 || i + 1 == knots.len() {
                    return 0.0;
                }
                let (a, b) = (slope(i - 1), slope(i));
                let (h0, h1) = (knots[i].0 - knots[i - 1].0, knots[i + 1].0 - knots[i].0);
                let (wa, wb) = (2.0 * h1 + h0, h1 + 2.0 * h0);
                if a <= 0.0 || b <= 0.0 { 0.0 } else { (wa + wb) / (wa / a + wb / b) }
            })
            .collect();
        Sweep { knots, speed }
    }

    /// How far the light is at `t`: the singing, with the unevenness of quick syllables taken out.
    fn glide(&self, t: f32) -> f32 {
        const AROUND: [f32; 7] = [-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0];
        AROUND.iter().map(|d| self.at(t + d)).sum::<f32>() / AROUND.len() as f32
    }

    /// How far the singing is at `t`.
    fn at(&self, t: f32) -> f32 {
        let i = self.knots.partition_point(|k| k.0 <= t);
        if i == 0 {
            return self.knots[0].1;
        }
        let Some(&(t1, x1)) = self.knots.get(i) else { return self.knots[i - 1].1 };
        let (t0, x0) = self.knots[i - 1];
        let h = t1 - t0;
        let u = (t - t0) / h;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * x0
            + (u3 - 2.0 * u2 + u) * h * self.speed[i - 1]
            + (3.0 * u2 - 2.0 * u3) * x1
            + (u3 - u2) * h * self.speed[i]
    }
}

/// Lays out a lane as wrapped rows, right-aligned if `right`.
fn lane_galley(ui: &Ui, text: &str, font: &FontId, w: f32, right: bool) -> Arc<Galley> {
    let col = Color32::PLACEHOLDER;
    let mut job = if crate::ui::bidi::has_rtl(text) {
        // Wrap in reading order, then lay each row out in drawing order.
        let mut job = LayoutJob::default();
        for (i, row) in rtl_rows(ui, text, font, w, 8).iter().enumerate() {
            if i > 0 {
                job.append("\n", 0.0, egui::TextFormat::simple(font.clone(), col));
            }
            crate::ui::bidi::push(&mut job, row, font.clone(), col);
        }
        job
    } else {
        LayoutJob::simple(text.to_owned(), font.clone(), col, w)
    };
    if right {
        job.halign = egui::Align::RIGHT;
    }
    ui.painter().layout_job(job)
}

/// How a lane is lit: what it looks like unsung and sung, and how much the difference shows.
#[derive(Clone, Copy)]
struct Light {
    dim: Color32,
    lit: Color32,
    /// 0 = all dim, 1 = sung parts fully lit.
    act: f32,
    /// Where the song is, in ms.
    pos: f64,
}

/// Paint a lane sharply, scaled about `origin`, with the sung part lit. The text rises a little as
/// it's sung. `em` is the size it was laid out at.
fn paint_lane(ui: &Ui, g: &Galley, lane: &Lane, origin: Pos2, scale: f32, em: f32, light: Light) {
    let atlas = ui.fonts(|f| f.font_image_resolution());
    let norm = vec2(1.0 / atlas[0] as f32, 1.0 / atlas[1] as f32);
    let rtl = crate::ui::bidi::has_rtl(&lane.text);
    let timed = !lane.words.is_empty();
    let chars = |w: &Word| w.text.chars().count();

    // Where each word ends along the lane, and for each glyph (there's one per character) its word
    // and where it starts. Right-to-left rows fill from the right, as a whole: which of their
    // glyphs belong to which word isn't known, so words count by their length.
    let mut ends = Vec::with_capacity(lane.words.len());
    let mut place: Vec<(usize, f32)> = Vec::new();
    if rtl {
        let all: f32 = g.rows.iter().map(|r| r.rect().width()).sum();
        let total = lane.words.iter().map(chars).sum::<usize>().max(1) as f32;
        let mut n = 0;
        for w in &lane.words {
            n += chars(w);
            ends.push(all * n as f32 / total);
        }
    } else if timed {
        let mut x = 0.0;
        let mut glyphs = g.rows.iter().flat_map(|r| &r.glyphs);
        for (k, w) in lane.words.iter().enumerate() {
            for glyph in glyphs.by_ref().take(chars(w)) {
                place.push((k, x));
                x += glyph.advance_width;
            }
            ends.push(x);
        }
    }
    let first = lane.words.first().map_or(0, |w| w.start);
    let front = if timed { Sweep::new(&lane.words, &ends, em).glide((light.pos - first as f64) as f32) } else { 0.0 };
    // How lit a point of a word is. In a pause the light waits between two words: the one before
    // still lights up fully, and the one after stays dark until it's about to be sung.
    let lit = |x: f32, word: Option<usize>| {
        let by_place = smooth((front - x) / (em * SOFT) + 0.5);
        let Some(w) = word.map(|k| &lane.words[k]) else { return by_place };
        let since = |t: u64| (light.pos - t as f64) as f32;
        by_place.max(smooth(since(w.end) / 260.0)) * smooth((since(w.start) + 260.0) / 260.0)
    };
    let rise = |x: f32| smooth((front - x) / (em * WAVE) + 0.15) * em * 0.06 * light.act;

    let mut m = egui::Mesh::with_texture(egui::TextureId::default());
    let mut n = 0;
    let mut before = 0.0;
    for row in &g.rows {
        let verts = &row.visuals.mesh.vertices;
        for (j, glyph) in row.glyphs.iter().enumerate() {
            let Some(quad) = verts.get(glyph.first_vertex as usize..glyph.first_vertex as usize + 4) else { continue };
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            let (word, start) = place.get(n + j).map_or((None, f32::MAX), |p| (Some(p.0), p.1));
            // Colours run straight from one edge of a shape to the other, and so does height: in
            // thin slices both follow their curves, through each letter and on into the next.
            let (left, right) = (quad[0], quad[3]);
            let wide = right.pos.x - left.pos.x;
            let slices = if timed && light.act > 0.0 { (wide / (em * 0.1)).ceil().clamp(1.0, 24.0) as u32 } else { 1 };
            let base = m.vertices.len() as u32;
            for i in 0..=slices {
                let t = i as f32 / slices as f32;
                let x = left.pos.x + wide * t;
                let along = if rtl { before + row.rect().width() - x } else { start + x - glyph.pos.x };
                let (glow, up) = if timed { (lit(along, word), rise(along)) } else { (1.0, 0.0) };
                let mut color = lerp_premul(light.dim, light.lit, glow * light.act);
                if glyph.is_color {
                    color = Color32::from_white_alpha(color.a());
                }
                let u = egui::lerp(left.uv.x..=right.uv.x, t) * norm.x;
                for (y, v) in [(left.pos.y, left.uv.y), (right.pos.y, right.uv.y)] {
                    let pos = origin + (row.pos.to_vec2() + vec2(x, y - up)) * scale;
                    m.vertices.push(egui::epaint::Vertex { pos, uv: pos2(u, v * norm.y), color });
                }
                if i > 0 {
                    let k = base + i * 2;
                    m.indices.extend([k - 2, k - 1, k, k - 1, k + 1, k]);
                }
            }
        }
        n += row.glyphs.len();
        before += row.rect().width();
    }
    ui.painter().add(m);
}

fn lerp_premul(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

impl App {
    /// The current song's lyrics in `area`, following playback. Lines can be clicked to jump there
    /// unless `live` is false.
    pub(crate) fn lyrics_sheet(&mut self, ui: &mut Ui, area: Rect, size: f32, backdrop: Backdrop, live: bool) {
        let note = |ui: &Ui, text: &str| {
            let g = wrap_galley(ui, text, heavy(size * 0.8), Color32::from_white_alpha(150), area.width(), 2);
            ui.painter().galley(pos2(area.left(), area.top() + area.height() * PIN), g, TEXT);
        };
        let Some(track) = &self.pb.track else {
            return note(ui, "Play something to see its lyrics.");
        };
        let Some(l) = self.lyrics.take_if(|l| l.uri == track.uri) else {
            return note(ui, "Looking for lyrics…");
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        // Room at the sides for the blur to spill over.
        child.set_clip_rect(area.expand2(vec2(size, 0.0)).intersect(ui.clip_rect()));
        if !l.found {
            note(ui, "No lyrics found for this song.");
        } else if !l.lines.is_empty() {
            self.timed_sheet(&mut child, area, &l.lines, size, backdrop, live);
        } else if l.plain.iter().any(|s| !s.is_empty()) {
            plain_sheet(&mut child, area, &l.plain, size, &track.uri);
        } else {
            note(ui, "♪  Instrumental");
        }
        self.lyrics = Some(l);
    }

    fn timed_sheet(&mut self, ui: &mut Ui, area: Rect, lines: &[LyricLine], size: f32, backdrop: Backdrop, live: bool) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let ppp = ctx.pixels_per_point();
        let target = self.pb.position_exact();
        let w = area.width();
        let old = self.sheet.take();
        let fits = |s: &Sheet| {
            s.uri == self.lyrics_req
                && s.serial == self.lyrics_serial
                && (s.width - w).abs() < 0.5
                && s.size == size
                && s.ppp == ppp
        };
        // Coming back to it, or to other words of the same song, starts in place.
        let mut sheet = old.filter(fits).unwrap_or_else(|| Sheet {
            uri: self.lyrics_req.clone(),
            serial: self.lyrics_serial,
            width: w,
            size,
            ppp,
            rows: rows_of(lines)
                .into_iter()
                .map(|kind| Row {
                    kind,
                    y: Spring::default(),
                    goal: 0.0,
                    hold: 0.0,
                    act: Spring::default(),
                    hover: 0.0,
                    soft: None,
                    soft_back: None,
                })
                .collect(),
            cur: usize::MAX,
            at: f64::MIN,
            clock: target,
            browse: 0.0,
            browse_until: 0.0,
        });
        let place = now - sheet.at > 1.0;
        let dt = if place { 0.0 } else { (now - sheet.at) as f32 };
        sheet.at = now;
        sheet.clock = if place { target } else { tick(sheet.clock, target, dt as f64, self.pb.playing) };
        let pos = sheet.clock as u64;

        let cur = row_at(&sheet.rows, lines, pos + LEAD_MS);
        let moved = cur != sheet.cur;
        sheet.cur = cur;

        // Scrolling by hand.
        let pointer = ui.ctx().pointer_hover_pos().filter(|p| area.contains(*p));
        let wheel = if pointer.is_some() { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if wheel != 0.0 {
            sheet.browse += wheel;
            sheet.browse_until = now + BROWSE_SECS;
        }
        let browsing = sheet.browse_until > now;
        if !browsing {
            sheet.browse = 0.0;
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64((sheet.browse_until - now).max(0.02)));
        }

        // Songs mostly in a right-to-left script align to the right; a second singer is always
        // across from the first.
        let rtl = lines.iter().filter(|l| crate::ui::bidi::is_rtl(&l.main.text)).count() * 2 > lines.len();
        // The text is laid out larger than it's shown, and shrunk: letters that move by less than a
        // pixel a frame would flicker between sharp and soft otherwise.
        let over = (130.0 / (size * GROW * ppp)).clamp(1.0, 2.0);
        let em = size * GROW * over;
        let (font, font_back) = (heavy(em), heavy(em * 0.62));
        let mut busy = false;

        // How lit each row is, then its size, then where it belongs.
        let mut laid: Vec<(Option<(Arc<Galley>, Option<Arc<Galley>>)>, f32, f32)> = Vec::new();
        for (i, r) in sheet.rows.iter_mut().enumerate() {
            let on = match r.kind {
                // Lines can overlap: both are lit until the first one ends.
                Kind::Line(x) => i == cur || (i < cur && i + 3 > cur && lines[x].end > pos),
                Kind::Break { end, .. } => i == cur && pos + LEAD_MS < end,
            };
            let to = on as u8 as f32;
            if place {
                r.act = Spring::at(to);
            } else {
                busy |= r.act.pull(to, 150.0, 25.0, dt);
            }
            let scale = egui::lerp(1.0 / GROW..=1.0, r.act.x) / over;
            match r.kind {
                Kind::Line(x) => {
                    let right = rtl != lines[x].second;
                    let g = lane_galley(ui, &lines[x].main.text, &font, w * over, right);
                    let back = lines[x].back.as_ref().map(|b| lane_galley(ui, &b.text, &font_back, w * over, right));
                    let h = g.size().y + back.as_ref().map_or(0.0, |b| b.size().y + em * 0.1);
                    laid.push((Some((g, back)), scale, h * scale + size * 0.62));
                }
                Kind::Break { .. } => laid.push((None, 1.0, r.act.x * size * 1.7)),
            }
        }
        let tops: Vec<f32> = laid
            .iter()
            .scan(0.0, |y, l| {
                let top = *y;
                *y += l.2;
                Some(top)
            })
            .collect();
        let pin = area.height() * PIN;
        let middle = |i: usize| tops[i] + laid[i].2 / 2.0;
        // By hand, it goes no further than its ends.
        sheet.browse = sheet.browse.clamp(middle(cur) - middle(tops.len() - 1), middle(cur) - middle(0));
        let shift = pin - middle(cur) + sheet.browse;

        for (i, r) in sheet.rows.iter_mut().enumerate() {
            let goal = tops[i] + shift;
            if place {
                r.goal = goal;
                r.y = Spring::at(goal);
                continue;
            }
            if browsing {
                // Follow the wheel exactly; what's left of other movement settles on top of it.
                r.y.x += wheel;
                r.goal += wheel;
                r.hold = 0.0;
            } else if moved {
                let behind = (i as f32 - cur as f32 + 1.0).clamp(0.0, 7.0);
                r.hold = now + behind as f64 * 0.04;
            }
            if now >= r.hold {
                r.goal = goal;
            }
            busy |= r.y.pull(r.goal, 180.0, 24.0, dt) || now < r.hold;
        }

        let mut atlas: Option<egui::ColorImage> = None;
        let unit = size * 1.9;
        let mut seek = None;
        let clock = sheet.clock;
        for (i, r) in sheet.rows.iter_mut().enumerate() {
            let (lanes, scale, h) = &laid[i];
            let top = area.top() + r.y.x;
            if top > area.bottom() + unit || top + h < area.top() - unit {
                (r.soft, r.soft_back) = (None, None);
                continue;
            }
            let mid = top + h / 2.0;
            let rim = (mid - area.top()).min(area.bottom() - mid) - h * 0.4;
            let rim = smooth(rim / 60.0);
            let (Kind::Line(x), Some((g, back))) = (r.kind, lanes) else {
                if let Kind::Break { start, end } = r.kind {
                    let x = if rtl { area.right() } else { area.left() };
                    busy |= r.act.x > 0.0 && self.pb.playing;
                    dots(ui, pos2(x, mid - size * 0.3), rtl, size, now, pos, (start, end), r.act.x * rim);
                }
                continue;
            };
            let line = &lines[x];
            let right = rtl != line.second;
            let origin = pos2(if right { area.right() } else { area.left() }, top);

            let bounds = Rect::from_min_size(origin + g.rect.min.to_vec2() * *scale, g.size() * *scale);
            let mut pointed = false;
            if live && rim > 0.2 {
                let resp = ui
                    .interact(bounds.expand(size * 0.15), Id::unique(("lyric", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                pointed = resp.hovered();
                if resp.clicked() {
                    seek = Some(line.start);
                }
            }
            let near = if pointed {
                1.0
            } else if browsing {
                0.8
            } else {
                0.0
            };
            r.hover += (near - r.hover) * if place { 1.0 } else { 1.0 - (-dt * 12.0).exp() };
            busy |= (near - r.hover).abs() > 0.01;

            // Further from the current line: dimmer and more blurred. Lines already sung are
            // dimmer than the ones to come.
            let away = ((mid - area.top() - pin).abs() - size * 0.6).max(0.0) / unit;
            let act = r.act.x.clamp(0.0, 1.0);
            let calm = (1.0 - act) * (1.0 - r.hover);
            let blur = (away.powf(0.6) * 0.95 * calm).min(SoftText::LEVELS);
            let rest = if i < cur { (0.42 - 0.035 * away).max(0.14) } else { (0.58 - 0.04 * away).max(0.2) };
            let rest = egui::lerp(rest..=0.8, r.hover);
            let dim = egui::lerp(rest..=0.4, act);
            let lit = egui::lerp(dim..=1.0, act);

            let sharp = (1.0 - blur).clamp(0.0, 1.0);
            let lane_at = |y: f32| origin + vec2(0.0, y * scale);
            let mut lane = |g: &Arc<Galley>, l: &Lane, at: Pos2, soft: &mut Option<SoftText>, em: f32, gain: f32| {
                if sharp < 1.0 {
                    if soft.is_none() {
                        let img = atlas.get_or_insert_with(|| ui.fonts(|f| f.image()));
                        // Half the screen's resolution is plenty for something blurred.
                        *soft = SoftText::new(&ctx, g, em, (over * 2.0).round() as usize, img);
                    }
                    if let Some(s) = soft {
                        s.paint(ui.painter(), at, *scale, blur, dim * gain * rim);
                    }
                }
                if sharp > 0.0 {
                    // Solid colours mixed with what's behind: see-through letters would be
                    // brighter where joined ones overlap.
                    let behind = backdrop.at(bounds.center());
                    let mix = |a: f32| lerp_color(behind, Color32::WHITE, a * gain).gamma_multiply(sharp * rim);
                    // A line without word times is lit as a whole.
                    let light = Light {
                        dim: mix(if l.words.is_empty() { lit } else { dim }),
                        lit: mix(lit),
                        act,
                        pos: clock + 60.0,
                    };
                    paint_lane(ui, g, l, at, *scale, em, light);
                }
            };
            lane(g, &line.main, lane_at(0.0), &mut r.soft, em, 1.0);
            if let (Some(g2), Some(b)) = (back, &line.back) {
                lane(g2, b, lane_at(g.size().y + em * 0.1), &mut r.soft_back, em * 0.62, 0.8);
            }
            let timed = [Some(&line.main), line.back.as_ref()].into_iter().flatten().filter_map(|l| l.words.last());
            busy |= self.pb.playing && act > 0.0 && timed.map(|w| w.end + 700).max().is_some_and(|end| end > pos);
        }

        if let Some(ms) = seek {
            sheet.browse_until = 0.0;
            self.acts.push(Act::Cmd(Cmd::Seek(ms)));
        }
        if busy {
            ctx.request_repaint();
        } else if self.pb.playing {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.sheet = Some(sheet);
    }

    /// Where the lyrics are from, as small links starting at `at`. Returns true while the pointer
    /// is on one.
    pub(crate) fn lyrics_credit(&self, ui: &mut Ui, at: Pos2) -> bool {
        let uri = self.pb.track.as_ref().map(|t| &t.uri);
        let Some(l) = self.lyrics.as_ref().filter(|l| l.found && Some(&l.uri) == uri) else { return false };
        let col = Color32::from_white_alpha(110);
        let mut x = at.x;
        let mut text = |ui: &Ui, s: &str, col: Color32| {
            let g = ui.painter().layout_no_wrap(s.to_owned(), body(12.0), col);
            let r = Rect::from_min_size(pos2(x, at.y), g.size());
            x = r.right();
            (g, r)
        };
        let mut over = false;
        for (i, (name, link)) in l.credit.iter().enumerate() {
            let (g, r) = text(ui, if i == 0 { "Lyrics from " } else { "  ·  " }, col);
            ui.painter().galley(r.min, g, col);
            let (g, r) = text(ui, name, TEXT);
            let resp = ui
                .interact(r.expand(3.0), Id::unique(("lyrics-credit", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let c = if resp.hovered() { TEXT } else { Color32::from_white_alpha(160) };
            ui.painter().galley_with_override_text_color(r.min, g, c);
            over |= resp.hovered();
            if resp.hovered() {
                ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, c));
            }
            if resp.clicked() && link.starts_with("https://") {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link));
            }
        }
        over
    }
}

/// Lyrics without times: plain text to scroll through.
fn plain_sheet(ui: &mut Ui, area: Rect, lines: &[String], size: f32, uri: &str) {
    let rtl = lines.iter().filter(|l| crate::ui::bidi::is_rtl(l)).count() * 2 > lines.len();
    egui::ScrollArea::vertical()
        .id_salt(("plain-lyrics", uri))
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.add_space(area.height() * 0.12);
            for line in lines {
                if line.is_empty() {
                    ui.add_space(size * 0.7);
                    continue;
                }
                let g = lane_galley(ui, line, &heavy(size * 0.8), area.width(), rtl);
                let (r, _) = ui.allocate_exact_size(vec2(area.width(), g.size().y), Sense::hover());
                let rim = (r.center().y - area.top()).min(area.bottom() - r.center().y) - r.height() / 2.0;
                let col = Color32::from_white_alpha((smooth(rim / 60.0) * 225.0) as u8);
                ui.painter().galley(pos2(if rtl { r.right() } else { r.left() }, r.top()), g, col);
                ui.add_space(size * 0.35);
            }
            ui.add_space(area.height() * 0.3);
        });
}

/// Three dots for a pause in the singing: they light up one after another as it passes, and
/// breathe while they wait.
#[allow(clippy::too_many_arguments)]
fn dots(ui: &Ui, at: Pos2, rtl: bool, size: f32, now: f64, pos: u64, span: (u64, u64), alpha: f32) {
    if alpha <= 0.01 {
        return;
    }
    let (start, end) = (span.0 as f32, span.1 as f32 - 600.0);
    let done = ((pos as f32 - start) / (end - start).max(1.0)).clamp(0.0, 1.0);
    let dir = if rtl { -1.0 } else { 1.0 };
    for k in 0..3 {
        let on = smooth(done * 3.0 - k as f32);
        let breath = 1.0 + 0.12 * ((now * 2.4 - k as f64 * 0.55).sin() as f32);
        let r = size * 0.155 * breath * egui::lerp(0.6..=1.0, alpha);
        let c = at + vec2(dir * size * (0.2 + 0.52 * k as f32), 0.0);
        let a = egui::lerp(0.3..=1.0, on) * alpha;
        ui.painter().circle_filled(c, r, Color32::from_white_alpha((a * 255.0) as u8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, end: u64) -> LyricLine {
        LyricLine { start, end, main: Lane { text: "x".into(), words: Vec::new() }, ..Default::default() }
    }

    #[test]
    fn long_pauses_get_a_row() {
        let lines = [line(9000, 11_000), line(12_000, 13_000), line(30_000, 0), line(60_000, 61_000)];
        let rows = rows_of(&lines);
        assert_eq!(
            rows,
            [
                Kind::Break { start: 0, end: 9000 },
                Kind::Line(0),
                Kind::Line(1),
                Kind::Break { start: 13_000, end: 30_000 },
                Kind::Line(2),
                // The third line's end isn't known, so neither is a pause after it.
                Kind::Line(3),
            ]
        );
    }

    fn words(times: &[(u64, u64)]) -> Vec<Word> {
        times.iter().map(|&(start, end)| Word { start, end, text: "la ".into() }).collect()
    }

    #[test]
    fn the_light_flows_through_the_words() {
        // Quick and slow words, a pause, words that overlap, one without a length.
        let w = words(&[(5000, 5100), (5150, 6000), (7000, 7200), (7100, 7400), (7400, 7400), (7400, 9000)]);
        let ends = [30.0, 90.0, 110.0, 150.0, 160.0, 220.0];
        let s = Sweep::new(&w, &ends, 20.0);
        // At a word's start the light is at its first letter; it waits out the pause before it.
        for (t, x) in [(0.0, 0.0), (150.0, 30.0), (1000.0, 90.0), (1500.0, 90.0), (2000.0, 90.0)] {
            assert!((s.at(t) - x).abs() < 0.01, "at {t}: {}", s.at(t));
        }
        assert!(s.at(4000.0) > 220.0);
        // It never goes back, and its speed changes little by little.
        let (mut last, mut v) = (s.glide(-500.0), 0.0);
        for i in 0..6000 {
            let x = s.glide(-500.0 + i as f32);
            let now = x - last;
            assert!(now > -1e-3, "back at {i}");
            assert!((now - v).abs() < 0.02, "jerk at {i}: {v} to {now}");
            (last, v) = (x, now);
        }
    }

    #[test]
    fn the_clock_makes_up_for_small_errors_smoothly() {
        // The player says it's 80 ms behind, then 90 ms ahead, of what was expected.
        let (mut clock, mut real) = (10_000.0, 9_920.0);
        for i in 0..600 {
            if i == 300 {
                real += 90.0;
            }
            real += 8.0;
            let next = tick(clock, real, 0.008, true);
            assert!((4.0..14.0).contains(&(next - clock)), "step {}", next - clock);
            clock = next;
        }
        assert!((clock - real).abs() < 2.0);
        // Seeking is immediate, and nothing moves while paused.
        assert_eq!(tick(clock, 60_000.0, 0.008, true), 60_000.0);
        assert_eq!(tick(5000.0, 5060.0, 0.008, false), 5000.0);
    }

    #[test]
    fn the_current_row_follows_the_song() {
        let lines = [line(9000, 11_000), line(12_000, 13_000), line(30_000, 31_000)];
        let rows: Vec<Row> = rows_of(&lines)
            .into_iter()
            .map(|kind| Row {
                kind,
                y: Spring::default(),
                goal: 0.0,
                hold: 0.0,
                act: Spring::default(),
                hover: 0.0,
                soft: None,
                soft_back: None,
            })
            .collect();
        for (pos, row) in [(0, 0), (8999, 0), (9000, 1), (11_500, 1), (12_000, 2), (13_000, 3), (99_000, 4)] {
            assert_eq!(row_at(&rows, &lines, pos), row, "at {pos}");
        }
    }
}
